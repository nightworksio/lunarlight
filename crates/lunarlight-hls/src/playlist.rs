//! A playlist as it was read: its tags, its addresses, the lines it
//! skipped, and its variables.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use crate::options::Limits;
use crate::value::Value;
use crate::variables::Variables;

/// Which of the two kinds of playlist it is (RFC 8216 §4.1), or that no
/// line says which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PlaylistKind {
    /// A media playlist: segments, and the tags that describe them.
    Media,
    /// A multivariant playlist, which RFC 8216 calls a master playlist: the
    /// variants and renditions a player chooses among.
    Multivariant,
    /// A playlist with no line that only one kind may have: its header and
    /// the tags both kinds may have, such as `EXT-X-VERSION` and
    /// `EXT-X-DEFINE`. It is an empty playlist of either kind, and naming
    /// one would tell a caller what no line says, so a caller that needs a
    /// kind decides. It may import variables, as a media playlist may.
    Either,
}

impl PlaylistKind {
    /// `media`, `multivariant` or `either`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Multivariant => "multivariant",
            Self::Either => "either",
        }
    }
}

/// A playlist read within its limits.
///
/// It borrows the text it was read from, so that
/// [`rewrite`](Self::rewrite) can give that text back with its addresses
/// changed and every other byte as it was.
///
/// Its addresses may carry tokens, so its `Debug` says what kind it is and
/// how many of each thing it holds, and nothing of what they say.
#[derive(Clone)]
pub struct Playlist<'t> {
    pub(crate) text: &'t str,
    pub(crate) kind: PlaylistKind,
    pub(crate) version: Option<u64>,
    pub(crate) tags: Vec<Tag<'t>>,
    pub(crate) addresses: Vec<Address>,
    pub(crate) skipped: Vec<Skipped>,
    pub(crate) variables: Variables,
    pub(crate) limits: Limits,
}

impl<'t> Playlist<'t> {
    /// The text it was read from.
    #[must_use]
    pub const fn text(&self) -> &'t str {
        self.text
    }

    /// Which kind of playlist it is.
    #[must_use]
    pub const fn kind(&self) -> PlaylistKind {
        self.kind
    }

    /// The version its `EXT-X-VERSION` names, if it has one.
    #[must_use]
    pub const fn version(&self) -> Option<u64> {
        self.version
    }

    /// Every tag read, `EXTM3U` first, in the order they are written. A tag
    /// that was skipped is not among them.
    #[must_use]
    pub fn tags(&self) -> &[Tag<'t>] {
        &self.tags
    }

    /// Every address, in the order they are written: each line that is
    /// one, and each attribute of a tag that is one.
    #[must_use]
    pub fn addresses(&self) -> &[Address] {
        &self.addresses
    }

    /// Every line that was not read as a tag or an address, with why.
    #[must_use]
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    /// The variables its `EXT-X-DEFINE` tags defined. A media playlist of
    /// this one, if it is a multivariant playlist, imports from these.
    #[must_use]
    pub const fn variables(&self) -> &Variables {
        &self.variables
    }
}

/// Its kind, its version, and how many tags, addresses, skipped lines and
/// variables it has.
impl fmt::Debug for Playlist<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Playlist")
            .field("kind", &self.kind)
            .field("version", &self.version)
            .field("tags", &self.tags.len())
            .field("addresses", &self.addresses.len())
            .field("skipped", &self.skipped.len())
            .field("variables", &self.variables.len())
            .finish()
    }
}

/// One tag, as it was read. Its value and its attributes' names are borrowed
/// from the text, as the [`Playlist`] borrows it, and outlive it.
///
/// Its `Debug` shows its name, its line and its attributes' names, and no
/// value, since a value may be an address with a token in it.
#[derive(Clone, PartialEq, Eq)]
pub struct Tag<'t> {
    pub(crate) line: usize,
    pub(crate) span: Range<usize>,
    pub(crate) name: &'static str,
    pub(crate) value: Option<&'t str>,
    pub(crate) attributes: Vec<Attribute<'t>>,
}

impl<'t> Tag<'t> {
    /// The line it is on, from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Where its line is in the text, in bytes, without its line end.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Its name, without the `#`: `EXT-X-KEY`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Its value, all that follows the first `:`, as it is written:
    /// `6.006,` for an `EXTINF`. `None` for a tag with no `:`.
    #[must_use]
    pub const fn value(&self) -> Option<&'t str> {
        self.value
    }

    /// Its attributes, in the order they are written, where its value is an
    /// attribute list; none otherwise.
    #[must_use]
    pub fn attributes(&self) -> &[Attribute<'t>] {
        &self.attributes
    }

    /// The value of its attribute `name`, matched exactly.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&Value> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
            .map(|attribute| &attribute.value)
    }
}

impl fmt::Debug for Tag<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self
            .attributes
            .iter()
            .map(|attribute| attribute.name)
            .collect();
        f.debug_struct("Tag")
            .field("line", &self.line)
            .field("name", &self.name)
            .field("attributes", &names)
            .finish_non_exhaustive()
    }
}

/// One attribute of a tag: its name, and its value with its variables
/// replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute<'t> {
    pub(crate) name: &'t str,
    pub(crate) value: Value,
}

impl<'t> Attribute<'t> {
    /// Its name.
    #[must_use]
    pub const fn name(&self) -> &'t str {
        self.name
    }

    /// Its value.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }
}

/// What an address is in its playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// A line of a media playlist: a media segment.
    Segment,
    /// The line after an `EXT-X-STREAM-INF`: a variant's media playlist.
    Variant,
    /// An attribute of a tag, which [`Address::tag`] and
    /// [`Address::attribute`] name.
    Attribute,
}

impl Role {
    /// `segment`, `variant` or `attribute`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Segment => "segment",
            Self::Variant => "variant",
            Self::Attribute => "attribute",
        }
    }
}

/// One address in a playlist: where it is, what it is, how it is written,
/// and what it resolves to.
///
/// It may carry a token, so its `Debug` says where it is and what it is,
/// and never what it says.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    pub(crate) line: usize,
    pub(crate) span: Range<usize>,
    pub(crate) role: Role,
    /// The names of its tag and its attribute: of one [`read`](crate::read)
    /// finds, the names this crate knows them by, which a playlist of many
    /// addresses holds no copies of.
    pub(crate) tag: Option<Cow<'static, str>>,
    pub(crate) attribute: Option<Cow<'static, str>>,
    /// Whether it is an attribute's value with no quotes of its own, which a
    /// new one is written in the place of with them.
    pub(crate) unquoted: bool,
    pub(crate) reference: String,
    pub(crate) resolved: Option<String>,
}

impl Address {
    /// The line it is on, from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Where it is written in the text, in bytes: a line's address without
    /// the spaces around it, an attribute's within its quotes, or, of one
    /// [`read_every`](crate::read_every) finds with no quotes around it, all
    /// that is written. This is what [`Playlist::rewrite`] replaces.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// What it is.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// The tag it is an attribute of, or the whole value of, without the `#`.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    /// The attribute it is the value of.
    #[must_use]
    pub fn attribute(&self) -> Option<&str> {
        self.attribute.as_deref()
    }

    /// The address as the playlist names it, its variables replaced.
    #[must_use]
    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// The address resolved against the playlist's own, as RFC 3986 §5.2
    /// resolves it; or, where the playlist was read without its address,
    /// the reference where it is absolute already. `None` for a relative
    /// reference with nothing to resolve it against.
    #[must_use]
    pub fn resolved(&self) -> Option<&str> {
        self.resolved.as_deref()
    }
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Address")
            .field("line", &self.line)
            .field("role", &self.role)
            .field("tag", &self.tag)
            .field("attribute", &self.attribute)
            .finish_non_exhaustive()
    }
}

/// Why a line was not read as a tag or an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Skip {
    /// The line is empty, or spaces alone. Blank lines are ignored (§4.1).
    Blank,
    /// The line opens with `#` and not with `#EXT`: a comment, which a
    /// client ignores (§4.1).
    Comment,
    /// The line opens with `#EXT` in another case, such as `#ext-x-key`.
    /// Tags are case sensitive, so it is a comment, and a player that reads
    /// it as a tag reads a playlist this reader did not.
    TagCase,
    /// The line is a tag this reader does not know, which a client ignores
    /// (§6.3.1 of the second edition). A newer client may know it, and
    /// fetch an address in it that is not among [`Playlist::addresses`].
    UnknownTag,
    /// The tag has an attribute starting with `REQ-` that it does not know,
    /// which makes a client ignore the whole tag (§6.3.1 of the second
    /// edition).
    RequiredAttribute,
    /// The line is the address of an `EXT-X-STREAM-INF` that was skipped,
    /// which a client ignores with it.
    SkippedVariant,
    /// The line opens with spaces and then `#`. RFC 8216 allows no space
    /// before a tag, and an address opens with no `#`, so it is neither. A
    /// player that trims its lines reads it as a tag or a comment, and may
    /// fetch an address in it that is not among [`Playlist::addresses`].
    Indented,
}

impl Skip {
    /// The reason's name, in `snake_case`: `blank`, `comment`, `tag_case`,
    /// `unknown_tag`, `required_attribute`, `skipped_variant` or
    /// `indented`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Blank => "blank",
            Self::Comment => "comment",
            Self::TagCase => "tag_case",
            Self::UnknownTag => "unknown_tag",
            Self::RequiredAttribute => "required_attribute",
            Self::SkippedVariant => "skipped_variant",
            Self::Indented => "indented",
        }
    }
}

/// A line that was skipped, and why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Skipped {
    pub(crate) line: usize,
    pub(crate) span: Range<usize>,
    pub(crate) reason: Skip,
}

impl Skipped {
    /// The line, from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Where the line is in the text, in bytes, without its line end.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Why it was skipped.
    #[must_use]
    pub const fn reason(&self) -> Skip {
        self.reason
    }
}
