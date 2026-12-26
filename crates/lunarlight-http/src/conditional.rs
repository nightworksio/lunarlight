//! A request that is answered only where what it names is, or is not, the
//! version its client holds (RFC 9110, section 13): the version a server
//! holds, told by an entity tag or by when it last changed, and what a
//! request's conditions make of it.
//!
//! ```
//! use lunarlight_http::Headers;
//! use lunarlight_http::conditional::{Conditions, EntityTag, Revision, Weighed};
//!
//! let held = Revision::new().tagged(EntityTag::read("\"v7\"").ok_or("no tag")?);
//! let headers = Headers::received([("If-None-Match", "\"v6\", \"v7\"")]);
//! let asked = Conditions::read("GET", &headers);
//! assert_eq!(asked.weigh(Some(&held)), Weighed::NotModified);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use jiff::Timestamp;
use lunarlight_encoding::encode_base64url;

use crate::date::{http_date, write_http_date};
use crate::headers::Headers;

/// The header that names the versions a request is for.
const IF_MATCH: &str = "if-match";

/// The header that names the versions a client holds.
const IF_NONE_MATCH: &str = "if-none-match";

/// The header that names when what a client holds was last changed.
const IF_MODIFIED_SINCE: &str = "if-modified-since";

/// The header that names when what a request is for was last changed.
const IF_UNMODIFIED_SINCE: &str = "if-unmodified-since";

/// The header that names the version a client holds a part of.
const IF_RANGE: &str = "if-range";

/// The headers a request's conditions are written in, in lower case.
pub const FIELDS: [&str; 5] = [
    IF_MATCH,
    IF_NONE_MATCH,
    IF_MODIFIED_SINCE,
    IF_UNMODIFIED_SINCE,
    IF_RANGE,
];

/// The headers that say what a body is, in lower case, which a `304` that
/// has no body leaves out (RFC 9110, section 15.4.5): a cache that read
/// them would take them for those of the body it keeps.
pub const OF_A_BODY: [&str; 8] = [
    "content-digest",
    "content-disposition",
    "content-encoding",
    "content-language",
    "content-length",
    "content-range",
    "content-type",
    "repr-digest",
];

/// Whether a `304` carries the header `name` that its `200` would, `name`
/// in any case: every one but those [`OF_A_BODY`], and but `Last-Modified`
/// where the version is `tagged`, as the tag tells it better.
#[must_use]
pub fn not_modified_keeps(name: &str, tagged: bool) -> bool {
    let is = |of: &str| name.eq_ignore_ascii_case(of);
    let of_a_body = OF_A_BODY.into_iter().any(is);
    let told_better = tagged && is("last-modified");
    !(of_a_body || told_better)
}

/// An entity tag (RFC 9110, section 8.8.3): what a version is told from
/// others by, an opaque text, and whether it is weak, which says that two
/// versions are as good as one another and not that they are the same bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntityTag {
    weak: bool,
    opaque: String,
}

impl EntityTag {
    /// `text` as one tag, whole: `"v1"`, or `W/"v1"`. Nothing where it is
    /// not written so, in printable ASCII: what RFC 9110 lets a tag hold
    /// past ASCII is read differently by each stack, and is no tag here.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let (tag, rest) = Self::at(text)?;
        rest.is_empty().then_some(tag)
    }

    /// The strong tag of the body whose SHA-256 is `digest`: two bodies of
    /// one tag are the same bytes. It is the digest in base64url.
    ///
    /// The digest is the caller's to make, through whichever cryptography
    /// its host has. It is of the body as it is sent, so of a body that is
    /// compressed, after it was.
    #[must_use]
    pub fn of_sha256(digest: &[u8; 32]) -> Self {
        Self {
            weak: false,
            opaque: encode_base64url(digest),
        }
    }

    /// The tag `text` starts with, and what follows it.
    fn at(text: &str) -> Option<(Self, &str)> {
        let (weak, quoted) = match text.strip_prefix("W/") {
            Some(quoted) => (true, quoted),
            None => (false, text),
        };
        let (opaque, rest) = quoted.strip_prefix('"')?.split_once('"')?;
        let tag = Self {
            weak,
            opaque: opaque.to_owned(),
        };
        opaque
            .bytes()
            .all(|byte| byte.is_ascii_graphic())
            .then_some((tag, rest))
    }

    /// Whether it is weak.
    #[must_use]
    pub const fn is_weak(&self) -> bool {
        self.weak
    }

    /// Whether the two are the same bytes' tag: neither is weak, and they
    /// say the same (section 8.8.3.2).
    #[must_use]
    pub fn strongly(&self, other: &Self) -> bool {
        !self.weak && !other.weak && self.opaque == other.opaque
    }

    /// Whether the two say the same, weak or not.
    #[must_use]
    pub fn weakly(&self, other: &Self) -> bool {
        self.opaque == other.opaque
    }
}

/// The tag as an `ETag` writes it.
impl std::fmt::Display for EntityTag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let weak = if self.weak { "W/" } else { "" };
        write!(f, "{weak}\"{}\"", self.opaque)
    }
}

/// The version a server holds of what a request names: its entity tag, and
/// the second it was last changed at, each where it is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revision {
    tag: Option<EntityTag>,
    modified: Option<Timestamp>,
}

impl Revision {
    /// A version nothing is known of but that there is one.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tag: None,
            modified: None,
        }
    }

    /// The same, told by `tag`.
    #[must_use]
    pub fn tagged(mut self, tag: EntityTag) -> Self {
        self.tag = Some(tag);
        self
    }

    /// The same, last changed at `at`, a `jiff` timestamp or a
    /// `SystemTime`, to the second. Nothing where that is before 1970, or
    /// past the last moment an HTTP date is written of.
    #[must_use]
    pub fn modified(mut self, at: impl TryInto<Timestamp>) -> Option<Self> {
        let at = at.try_into().ok()?;
        if at < Timestamp::UNIX_EPOCH {
            return None;
        }
        self.modified = Some(Timestamp::from_second(at.as_second()).ok()?);
        Some(self)
    }

    /// Its entity tag, where it has one.
    #[must_use]
    pub const fn tag(&self) -> Option<&EntityTag> {
        self.tag.as_ref()
    }

    /// The headers an answer of it says it in, `etag` and `last-modified`,
    /// each where it is known.
    #[must_use]
    pub fn write(&self) -> Vec<(&'static str, String)> {
        let tag = self.tag.as_ref().map(|tag| ("etag", tag.to_string()));
        let modified = self.modified.and_then(write_http_date);
        let modified = modified.map(|date| ("last-modified", date));
        tag.into_iter().chain(modified).collect()
    }
}

/// What a request's conditions make of the version a server holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weighed {
    /// The request is carried out, and answered as one with no condition.
    Holds,
    /// The client holds the version there is: a `304`.
    NotModified,
    /// The request is for another version: a `412`, and nothing is done.
    Failed,
}

impl Weighed {
    /// Its name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Holds => "holds",
            Self::NotModified => "not_modified",
            Self::Failed => "failed",
        }
    }
}

/// The conditions a request is to be answered under: its `If-Match`,
/// `If-Unmodified-Since`, `If-None-Match`, `If-Modified-Since` and
/// `If-Range`, and whether it reads.
///
/// It holds those headers alone, to be weighed once the version there is is
/// known.
#[derive(Debug, Clone, Default)]
pub struct Conditions {
    /// Whether the request is a `GET` or a `HEAD`, which a client that
    /// holds the version is answered a `304` to.
    reads: bool,
    headers: Headers,
}

impl Conditions {
    /// The conditions of a request of `method`, spelt as HTTP spells it,
    /// whose headers are `headers`.
    #[must_use]
    pub fn read(method: &str, headers: &Headers) -> Self {
        let own = headers
            .iter()
            .filter(|(name, _)| FIELDS.iter().any(|field| name.eq_ignore_ascii_case(field)));
        Self {
            reads: matches!(method, "GET" | "HEAD"),
            headers: Headers::received(
                own.map(|(name, value)| (name.clone(), value.expose().to_string())),
            ),
        }
    }

    /// What they make of `held`, the version there is, or of there being
    /// none, in the order RFC 9110, section 13.2.2 gives:
    ///
    /// 1. an `If-Match` that names no strong tag of it, or without one an
    ///    `If-Unmodified-Since` it changed after, is [`Weighed::Failed`];
    /// 2. an `If-None-Match` that names a tag of it is
    ///    [`Weighed::NotModified`] for a request that reads and
    ///    [`Weighed::Failed`] for any other; without one, so is an
    ///    `If-Modified-Since` it did not change after for a request that
    ///    reads, and another passes over it;
    /// 3. and else it [holds](Weighed::Holds).
    ///
    /// `*` names whatever version there is, so `If-None-Match: *` lets a
    /// request make what is not there yet and no more.
    ///
    /// A time that cannot be read, or that is given twice, is passed over,
    /// as is one for a version whose time is not known. A list of tags that
    /// cannot be read is passed over by a request that reads, and fails one
    /// that changes something: its client meant to hold the change to a
    /// version. Either way the time after it is not asked in its place.
    #[must_use]
    pub fn weigh(&self, held: Option<&Revision>) -> Weighed {
        let modified = held.and_then(|held| held.modified);
        let unmatched = match self.named(IF_MATCH) {
            Named::These(listed) => !listed.names(held, EntityTag::strongly),
            Named::Unread => !self.reads,
            Named::Nothing => changed_after(self.date(IF_UNMODIFIED_SINCE), modified),
        };
        if unmatched {
            return Weighed::Failed;
        }
        let same = match self.named(IF_NONE_MATCH) {
            Named::These(listed) => listed.names(held, EntityTag::weakly),
            Named::Unread => !self.reads,
            Named::Nothing => {
                let since = self.date(IF_MODIFIED_SINCE).filter(|_| self.reads);
                since.is_some() && modified.is_some() && !changed_after(since, modified)
            }
        };
        match (same, self.reads) {
            (false, _) => Weighed::Holds,
            (true, true) => Weighed::NotModified,
            (true, false) => Weighed::Failed,
        }
    }

    /// Whether a part of `held` may be answered, as the request's
    /// `If-Range` has it: where it names none, and where it names `held` by
    /// a strong tag, or by the very second it was last changed at where it
    /// has no tag (section 13.1.5). Where it may not, the whole is answered.
    ///
    /// Two versions may be of one second, and a part of the one joined to
    /// what a client has of the other is neither. A client that was told a
    /// tag has no use for the date, so only a version with no better name is
    /// named by it.
    #[must_use]
    pub fn lets_a_part_of(&self, held: &Revision) -> bool {
        match self.values(IF_RANGE).as_slice() {
            [] => true,
            [named] => match EntityTag::read(named) {
                Some(named) => held.tag.as_ref().is_some_and(|own| own.strongly(&named)),
                None => {
                    held.tag.is_none()
                        && held.modified.is_some()
                        && http_date(named) == held.modified
                }
            },
            _ => false,
        }
    }

    /// Each value the request holds of the header `name`, in order.
    fn values(&self, name: &str) -> Vec<String> {
        let values = self.headers.all(name);
        values
            .map(|value| value.expose().trim_matches([' ', '\t']).to_owned())
            .collect()
    }

    /// What the request names in the field of tags `name`, several lines of
    /// which are one list.
    fn named(&self, name: &str) -> Named {
        let values = self.values(name);
        if values.is_empty() {
            return Named::Nothing;
        }
        Listed::read(&values.join(", ")).map_or(Named::Unread, Named::These)
    }

    /// The second the one date the request holds as `name` names; nothing
    /// where it holds none, more than one, or one that is no HTTP date.
    fn date(&self, name: &str) -> Option<Timestamp> {
        match self.values(name).as_slice() {
            [one] => http_date(one),
            _ => None,
        }
    }
}

/// Whether what was last changed at `modified` changed after `since`, where
/// both are known.
fn changed_after(since: Option<Timestamp>, modified: Option<Timestamp>) -> bool {
    matches!((since, modified), (Some(since), Some(modified)) if modified > since)
}

/// What a request names in a field of tags. The three are weighed apart: a
/// request without the field is weighed by the time that follows it, and
/// one whose field cannot be read is not.
enum Named {
    /// The request holds no such field.
    Nothing,
    /// It holds one, which cannot be read.
    Unread,
    /// The versions it names.
    These(Listed),
}

/// What an `If-Match` or an `If-None-Match` names: any version at all, or
/// the tags of some.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Listed {
    /// `*`: any version there is.
    Any,
    /// The tags, in the order written.
    Tags(Vec<EntityTag>),
}

impl Listed {
    /// `text` as the field writes it: `*`, or tags parted by commas, with
    /// space around each. Nothing where it is not written so, an empty
    /// member among it.
    fn read(text: &str) -> Option<Self> {
        let text = text.trim_matches([' ', '\t']);
        if text == "*" {
            return Some(Self::Any);
        }
        let mut tags = Vec::new();
        let mut rest = text;
        loop {
            let (tag, after) = EntityTag::at(rest)?;
            tags.push(tag);
            let after = after.trim_start_matches([' ', '\t']);
            if after.is_empty() {
                return Some(Self::Tags(tags));
            }
            rest = after.strip_prefix(',')?.trim_start_matches([' ', '\t']);
        }
    }

    /// Whether it names `held`: any version, where there is one, or a tag
    /// that is its own as `same` compares the two.
    fn names(
        &self,
        held: Option<&Revision>,
        same: impl Fn(&EntityTag, &EntityTag) -> bool,
    ) -> bool {
        match self {
            Self::Any => held.is_some(),
            Self::Tags(tags) => held
                .and_then(Revision::tag)
                .is_some_and(|own| tags.iter().any(|named| same(own, named))),
        }
    }
}

#[cfg(test)]
mod tests;
