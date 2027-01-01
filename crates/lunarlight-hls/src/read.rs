//! A playlist read, line by line, within its limits.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;

use lunarlight_http::reference::{self, resolve};
use lunarlight_lines::{Ends, split};
use lunarlight_secret::SecretText;

use crate::attributes::{self, Pair};
use crate::error::{Error, Kind};
use crate::options::{Limits, Options};
use crate::playlist::{Address, Attribute, Playlist, PlaylistKind, Role, Skip, Skipped, Tag};
use crate::tags::{self, Form, Group, Known};
use crate::value::{Value, float, integer};
use crate::variables::{self, Unqueried, Unreplaced, Variables};

/// What the first line of every playlist is (RFC 8216 §4.3.1.1).
const HEADER: &str = "#EXTM3U";

/// What every tag opens with.
const TAG: &str = "#EXT";

/// The tag a variant is, whose address is the line after it.
pub(crate) const VARIANT: &str = "EXT-X-STREAM-INF";

/// The tag a variable is defined with.
pub(crate) const DEFINE: &str = "EXT-X-DEFINE";

/// The attributes of `EXT-X-DEFINE` that name its variable. They are
/// names, which no reference is replaced in.
const NAMING: [&str; 3] = ["NAME", "IMPORT", "QUERYPARAM"];

/// `bytes` read as an HLS playlist, of either kind, within `options`.
///
/// Every line is a tag, an address, or skipped with its reason. Each
/// address is found, its variables replaced, and resolved against
/// [`Options::address`]. Nothing is fetched: an `IMPORT` reads the
/// variables [`Options::imported`] hands over.
///
/// # Errors
///
/// Where the text passes a limit, is not a playlist as RFC 8216 §4 writes
/// one, or names a variable it cannot have, as [`Kind`] says.
///
/// ```
/// use lunarlight_hls::{Options, PlaylistKind, Role, read};
///
/// let text = "#EXTM3U\n#EXT-X-TARGETDURATION:10\n#EXT-X-KEY:METHOD=AES-128,URI=\"../key\"\n#EXTINF:9.009,\nfirst.ts\n";
/// let options = Options::new().address("https://media.example/show/main.m3u8");
/// let playlist = read(text.as_bytes(), &options)?;
/// assert_eq!(playlist.kind(), PlaylistKind::Media);
/// let resolved: Vec<_> = playlist.addresses().iter().map(|address| address.resolved()).collect();
/// assert_eq!(resolved, [Some("https://media.example/key"), Some("https://media.example/show/first.ts")]);
/// assert_eq!(playlist.addresses()[1].role(), Role::Segment);
/// # Ok::<(), lunarlight_hls::Error>(())
/// ```
pub fn read<'t>(bytes: &'t [u8], options: &Options) -> Result<Playlist<'t>, Error> {
    let limits = options.limits;
    let text = opened(bytes, limits)?;
    if text.starts_with('\u{feff}') {
        return Err(Error::new(Kind::ByteOrderMark, text, 0));
    }
    if let Some(at) = control(text) {
        return Err(Error::new(Kind::ControlCharacter, text, at));
    }
    let exposed = options.address.as_ref().map(SecretText::expose);
    let base = exposed.as_deref().map(String::as_str);
    based(base, text)?;
    let mut reader = Reader {
        text,
        options,
        base,
        budget: limits.most_expanded(),
        variables: Variables::new(),
        tags: Vec::new(),
        addresses: Vec::new(),
        skipped: Vec::new(),
        once: BTreeSet::new(),
        version: None,
        media: None,
        multivariant: None,
        variant: None,
        import: None,
    };
    for line in split(text, Ends::Newline) {
        // The empty line after the last line end is no line of the
        // playlist: RFC 8216 ends lines, it does not part them.
        if line.number > 1 && line.whole.is_empty() {
            break;
        }
        if line.number > limits.most_lines() {
            let limit = limits.most_lines();
            return Err(Error::new(
                Kind::TooManyLines { limit },
                text,
                line.whole.start,
            ));
        }
        if line.number == 1 && text.get(line.content.clone()) != Some(HEADER) {
            return Err(Error::new(Kind::NotAPlaylist, text, 0));
        }
        reader.line(line.number, line.content)?;
    }
    reader.finish(limits)
}

/// The text of `bytes`, within the bytes `limits` allow.
pub(crate) fn opened(bytes: &[u8], limits: Limits) -> Result<&str, Error> {
    let limit = limits.most_bytes();
    if bytes.len() > limit {
        let read = bytes.get(..limit).unwrap_or_default();
        return Err(Error::in_bytes(Kind::TooLarge { limit }, read, limit));
    }
    std::str::from_utf8(bytes)
        .map_err(|error| Error::in_bytes(Kind::Encoding, bytes, error.valid_up_to()))
}

/// Refuses a `base` that `text` was fetched from and nothing can be resolved
/// against.
pub(crate) fn based(base: Option<&str>, text: &str) -> Result<(), Error> {
    if base.is_some_and(|base| reference::split(base).scheme.is_none()) {
        return Err(Error::new(Kind::RelativeBase, text, 0));
    }
    Ok(())
}

/// Where the first control character of `text` is that is not a line end:
/// a line feed, or a carriage return before one (RFC 8216 §4.1). A tab is
/// one of them.
fn control(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    text.char_indices()
        .find(|(at, character)| {
            character.is_control()
                && *character != '\n'
                && !(*character == '\r' && bytes.get(at.saturating_add(1)) == Some(&b'\n'))
        })
        .map(|(at, _)| at)
}

/// An `EXT-X-STREAM-INF` whose address has not come yet.
struct Variant {
    /// Where the tag is.
    at: usize,
    /// Whether the tag was skipped, and its address with it.
    skipped: bool,
}

/// What a reader holds between one line and the next.
struct Reader<'t, 'o> {
    text: &'t str,
    options: &'o Options,
    base: Option<&'o str>,
    /// The bytes references may still add.
    budget: usize,
    variables: Variables,
    tags: Vec<Tag>,
    addresses: Vec<Address>,
    skipped: Vec<Skipped>,
    /// The tags read that may appear once.
    once: BTreeSet<&'static str>,
    version: Option<u64>,
    /// Where the first line that makes it a media playlist is.
    media: Option<usize>,
    /// Where the first line that makes it a multivariant playlist is.
    multivariant: Option<usize>,
    variant: Option<Variant>,
    /// Where the first `IMPORT` is.
    import: Option<usize>,
}

impl<'t> Reader<'t, '_> {
    fn error(&self, kind: Kind, at: usize) -> Error {
        Error::new(kind, self.text, at)
    }

    fn skip(&mut self, line: usize, span: Range<usize>, reason: Skip) {
        self.skipped.push(Skipped { line, span, reason });
    }

    /// One line, as its content `span` holds it.
    fn line(&mut self, line: usize, span: Range<usize>) -> Result<(), Error> {
        let content = self.text.get(span.clone()).unwrap_or_default();
        let trimmed = content.trim_start_matches(' ');
        if trimmed.is_empty() {
            self.skip(line, span, Skip::Blank);
            Ok(())
        } else if content.starts_with('#') {
            self.hashed(line, span, content)
        } else if trimmed.starts_with('#') {
            // Neither a tag nor an address: a player that trims the line
            // reads a tag or a comment where one that does not reads an
            // address, so it is skipped with a reason a caller can refuse.
            self.skip(line, span, Skip::Indented);
            Ok(())
        } else {
            self.address_line(line, span, content)
        }
    }

    /// A line that opens with `#`: a tag, or a comment.
    fn hashed(&mut self, line: usize, span: Range<usize>, content: &'t str) -> Result<(), Error> {
        let named = content.get(1..).unwrap_or_default();
        let (name, value) = match named.split_once(':') {
            Some((name, value)) => (name, Some(value)),
            None => (named, None),
        };
        if let Some(known) = tags::known(name) {
            return self.tag(line, span, known, value);
        }
        let reason = if tags::known(&name.to_ascii_uppercase()).is_some() {
            Skip::TagCase
        } else if content.starts_with(TAG) {
            Skip::UnknownTag
        } else {
            Skip::Comment
        };
        self.skip(line, span, reason);
        Ok(())
    }

    /// A line that is an address.
    fn address_line(
        &mut self,
        line: usize,
        span: Range<usize>,
        content: &str,
    ) -> Result<(), Error> {
        // RFC 8216 allows no space around an address, and an address holds
        // none, so the spaces around one are read off it: what is left is
        // what any reader takes it to be.
        let start = span.start.saturating_add(
            content
                .len()
                .saturating_sub(content.trim_start_matches(' ').len()),
        );
        let end = span.end.saturating_sub(
            content
                .len()
                .saturating_sub(content.trim_end_matches(' ').len()),
        );
        let role = match self.variant.take() {
            Some(Variant { skipped: true, .. }) => {
                self.skip(line, span, Skip::SkippedVariant);
                return Ok(());
            }
            Some(_) => Role::Variant,
            None => {
                self.group(Group::Media, span.start)?;
                Role::Segment
            }
        };
        let written = self.text.get(start..end).unwrap_or_default();
        let reference = self.substituted(written, start)?;
        self.found(line, start..end, role, None, reference)
    }

    /// An address found at `span`, as `reference` names it.
    fn found(
        &mut self,
        line: usize,
        span: Range<usize>,
        role: Role,
        named: Option<(&str, &str)>,
        reference: String,
    ) -> Result<(), Error> {
        if reference.is_empty() {
            return Err(self.error(Kind::EmptyAddress, span.start));
        }
        // Without a base, an absolute reference is its own: resolving it
        // against itself takes its dot segments out as any base would.
        let resolved = resolve(self.base.unwrap_or(&reference), &reference);
        let (tag, attribute) = named.map_or((None, None), |(tag, attribute)| {
            (Some(tag.to_owned()), Some(attribute.to_owned()))
        });
        self.addresses.push(Address {
            line,
            span,
            role,
            tag,
            attribute,
            unquoted: false,
            reference,
            resolved,
        });
        Ok(())
    }

    /// `text`, at byte `at`, with its references replaced.
    fn substituted(&mut self, text: &str, at: usize) -> Result<String, Error> {
        variables::substituted(text, &self.variables, &mut self.budget)
            .map(Cow::into_owned)
            .map_err(|unreplaced| match unreplaced {
                Unreplaced::Undefined(within) => {
                    self.error(Kind::UndefinedVariable, at.saturating_add(within))
                }
                Unreplaced::Expanded => {
                    let limit = self.options.limits.most_expanded();
                    self.error(Kind::TooExpanded { limit }, at)
                }
            })
    }

    /// A line of a tag of `group` at `at`, which may make the playlist one
    /// of both kinds.
    fn group(&mut self, group: Group, at: usize) -> Result<(), Error> {
        let (own, other) = match group {
            Group::Either => return Ok(()),
            Group::Media => (&mut self.media, self.multivariant),
            Group::Multivariant => (&mut self.multivariant, self.media),
        };
        if other.is_some() {
            return Err(Error::new(Kind::MixedKinds, self.text, at));
        }
        own.get_or_insert(at);
        Ok(())
    }

    /// A tag this reader knows.
    fn tag(
        &mut self,
        line: usize,
        span: Range<usize>,
        known: &'static Known,
        value: Option<&'t str>,
    ) -> Result<(), Error> {
        let at = span.start;
        let value_at = at.saturating_add(known.name.len()).saturating_add(2);
        let pairs = match (known.form, value) {
            (Form::Attributes, Some(list)) => attributes::split(list, value_at)
                .map_err(|stop| self.error(Kind::BadAttributes, stop))?,
            (form, value) if formed(form, value) => Vec::new(),
            _ => return Err(self.error(Kind::BadTag, at)),
        };
        let mut names = BTreeSet::new();
        for pair in &pairs {
            if !names.insert(self.text.get(pair.name.clone()).unwrap_or_default()) {
                return Err(self.error(Kind::RepeatedAttribute, pair.name.start));
            }
        }
        if names
            .iter()
            .any(|name| name.starts_with("REQ-") && !tags::knows_required(known.name, name))
        {
            if known.name == VARIANT {
                self.open_variant(at, true)?;
            }
            self.skip(line, span, Skip::RequiredAttribute);
            return Ok(());
        }
        if known.once && !self.once.insert(known.name) {
            return Err(self.error(Kind::RepeatedTag, at));
        }
        self.group(known.group, at)?;
        if known.name == "EXT-X-VERSION" {
            self.version = value.and_then(integer);
        }
        let attributes = self.attributes(known, &pairs)?;
        let class = attributes
            .iter()
            .find(|attribute| attribute.name == "CLASS")
            .and_then(|attribute| attribute.value.as_quoted());
        let addressed = tags::addresses(known, class);
        for (pair, attribute) in pairs.iter().zip(&attributes) {
            if !addressed.contains(&attribute.name.as_str()) {
                continue;
            }
            let Some(reference) = attribute.value.as_quoted() else {
                return Err(self.error(Kind::UnquotedAddress, pair.value.start));
            };
            let inside = pair.value.start.saturating_add(1)..pair.value.end.saturating_sub(1);
            let owner = Some((known.name, attribute.name.as_str()));
            self.found(line, inside, Role::Attribute, owner, reference.to_owned())?;
        }
        if known.name == DEFINE {
            self.define(&attributes, at)?;
        }
        if known.name == VARIANT {
            self.open_variant(at, false)?;
        }
        self.tags.push(Tag {
            line,
            span,
            name: known.name.to_owned(),
            value: value.map(str::to_owned),
            attributes,
        });
        Ok(())
    }

    /// The attributes of a tag, their quoted strings and hexadecimal
    /// sequences with their references replaced (§4.3 of the second
    /// edition).
    fn attributes(&mut self, known: &Known, pairs: &[Pair]) -> Result<Vec<Attribute>, Error> {
        let mut attributes = Vec::with_capacity(pairs.len());
        for pair in pairs {
            let name = self.text.get(pair.name.clone()).unwrap_or_default();
            let written = self.text.get(pair.value.clone()).unwrap_or_default();
            let naming = known.name == DEFINE && NAMING.contains(&name);
            let value = if pair.quoted {
                let inside = written
                    .get(1..written.len().saturating_sub(1))
                    .unwrap_or_default();
                let text = if naming {
                    inside.to_owned()
                } else {
                    self.substituted(inside, pair.value.start.saturating_add(1))?
                };
                Value::quoted(text)
            } else if written.starts_with("0x") || written.starts_with("0X") {
                Value::unquoted(self.substituted(written, pair.value.start)?)
            } else {
                Value::unquoted(written.to_owned())
            };
            attributes.push(Attribute {
                name: name.to_owned(),
                value,
            });
        }
        Ok(attributes)
    }

    /// The variable an `EXT-X-DEFINE` at `at` defines (§4.4.2.3 of the
    /// second edition).
    fn define(&mut self, attributes: &[Attribute], at: usize) -> Result<(), Error> {
        let get = |name: &str| {
            attributes
                .iter()
                .find(|attribute| attribute.name == name)
                .map(|attribute| &attribute.value)
        };
        let mut naming = NAMING
            .iter()
            .filter_map(|attribute| get(attribute).map(|value| (*attribute, value)));
        let (Some((how, named)), None) = (naming.next(), naming.next()) else {
            return Err(self.error(Kind::BadDefine, at));
        };
        let name = named
            .as_quoted()
            .filter(|name| variables::is_name(name))
            .ok_or_else(|| self.error(Kind::BadDefine, at))?;
        let given = get("VALUE");
        if given.is_some() != (how == "NAME") {
            return Err(self.error(Kind::BadDefine, at));
        }
        let value = match how {
            "NAME" => given
                .and_then(Value::as_quoted)
                .map(str::to_owned)
                .ok_or_else(|| self.error(Kind::BadDefine, at))?,
            "IMPORT" => {
                self.import.get_or_insert(at);
                self.options
                    .imported
                    .as_ref()
                    .and_then(|imported| imported.get(name))
                    .map(str::to_owned)
                    .ok_or_else(|| self.error(Kind::UnimportedVariable, at))?
            }
            _ => {
                let base = self
                    .base
                    .ok_or_else(|| self.error(Kind::MissingQueryParameter, at))?;
                variables::query_parameter(base, name).map_err(|unqueried| match unqueried {
                    Unqueried::Missing => self.error(Kind::MissingQueryParameter, at),
                    Unqueried::Bad => self.error(Kind::BadQueryParameter, at),
                })?
            }
        };
        let defined = std::mem::take(&mut self.variables).with(name, &value);
        self.variables = defined.ok_or_else(|| self.error(Kind::RepeatedVariable, at))?;
        Ok(())
    }

    /// An `EXT-X-STREAM-INF` at `at`, whose address is the next line that
    /// is one. One before it whose address has not come has none.
    fn open_variant(&mut self, at: usize, skipped: bool) -> Result<(), Error> {
        if let Some(open) = self.variant.replace(Variant { at, skipped })
            && !open.skipped
        {
            return Err(self.error(Kind::VariantWithoutAddress, open.at));
        }
        Ok(())
    }

    /// The playlist, once every line is read.
    fn finish(self, limits: Limits) -> Result<Playlist<'t>, Error> {
        if let Some(Variant { at, skipped: false }) = self.variant {
            return Err(self.error(Kind::VariantWithoutAddress, at));
        }
        if let (Some(at), Some(_)) = (self.import, self.multivariant) {
            return Err(self.error(Kind::BadDefine, at));
        }
        let kind = match (self.media, self.multivariant) {
            (Some(_), _) => PlaylistKind::Media,
            (None, Some(_)) => PlaylistKind::Multivariant,
            (None, None) => PlaylistKind::Either,
        };
        Ok(Playlist {
            text: self.text,
            kind,
            version: self.version,
            tags: self.tags,
            addresses: self.addresses,
            skipped: self.skipped,
            variables: self.variables,
            limits,
        })
    }
}

/// Whether a tag of `form` may have `value`, for every form but an
/// attribute list.
fn formed(form: Form, value: Option<&str>) -> bool {
    match (form, value) {
        (Form::Bare, None) => true,
        (Form::Integer, Some(value)) => integer(value).is_some(),
        (Form::Enumerated, Some(value)) => {
            Value::new(value).is_some_and(|value| !value.is_quoted())
        }
        (Form::Inf, Some(value)) => value
            .split_once(',')
            .is_some_and(|(duration, _)| float(duration).is_some()),
        (Form::ByteRange, Some(value)) => {
            let (length, offset) = value
                .split_once('@')
                .map_or((value, None), |(length, offset)| (length, Some(offset)));
            integer(length).is_some() && offset.is_none_or(|offset| integer(offset).is_some())
        }
        (Form::Text, Some(value)) => !value.is_empty(),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
