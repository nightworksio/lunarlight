//! Values a page keeps in a browser's storage, each under a name of its own.
//!
//! What a page writes to `localStorage` or `sessionStorage` is read by every
//! script of its origin, stays on the person's machine and is never sent
//! anywhere it could be withdrawn from. So a credential is never kept there,
//! and a name that names one is refused: an application that keeps a token
//! for its requests keeps it in a cookie the page cannot read.

use lunarlight_secret::withheld::names_a_key;

/// The longest prefix of a [`Shelf`], in characters.
pub const MOST_PREFIX: usize = 64;

/// The longest name of a value, in characters.
pub const MOST_NAME: usize = 128;

/// The longest value that is kept, in UTF-16 code units, which a browser
/// counts its storage in. A browser holds about five million of them for an
/// origin, keys and values together, so one value takes a fifth at most and
/// leaves room for the others.
pub const MOST_KEPT: usize = 1_048_576;

/// What stands between a shelf's prefix and a name in a key. Neither holds
/// it, so a key is read back into its two parts one way only.
const JOINT: char = ':';

/// The storage of a browser a value is kept in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Area {
    /// `localStorage`, which stays once the tab is closed.
    Local,
    /// `sessionStorage`, which ends with the tab.
    Session,
}

impl Area {
    /// Both areas.
    pub const ALL: [Self; 2] = [Self::Local, Self::Session];

    /// The area's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Session => "session",
        }
    }
}

lunarlight_named::named!(Area);

/// Why a value is not kept, or not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unkept {
    /// The prefix is empty, longer than [`MOST_PREFIX`], or holds a
    /// character other than an ASCII letter, a digit, `-`, `_`, `.` or `/`.
    Prefix,
    /// The name is, by the same rule and [`MOST_NAME`].
    Name,
    /// The prefix or the name names a credential, which is never kept in a
    /// browser's storage.
    Secret,
    /// The value is longer than [`MOST_KEPT`].
    Long,
    /// The page has no such storage.
    Missing,
    /// The browser's storage for the origin is full.
    Full,
    /// The browser refused it: the person's setting, or a page framed by
    /// another site's.
    Refused,
    /// The browser threw anything else.
    Failed,
}

impl Unkept {
    /// Every reason.
    pub const ALL: [Self; 8] = [
        Self::Prefix,
        Self::Name,
        Self::Secret,
        Self::Long,
        Self::Missing,
        Self::Full,
        Self::Refused,
        Self::Failed,
    ];

    /// The reason's name, in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Prefix => "prefix",
            Self::Name => "name",
            Self::Secret => "secret",
            Self::Long => "long",
            Self::Missing => "missing",
            Self::Full => "full",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }

    /// Why a value is not kept, where the browser threw an error named
    /// `thrown`. A browser says its storage is full by `QuotaExceededError`,
    /// and an older Firefox by a name of its own, and says it refused by
    /// `SecurityError`.
    #[must_use]
    pub fn thrown(thrown: &str) -> Self {
        match thrown {
            "QuotaExceededError" | "NS_ERROR_DOM_QUOTA_REACHED" => Self::Full,
            "SecurityError" => Self::Refused,
            _ => Self::Failed,
        }
    }
}

lunarlight_named::named!(Unkept);

/// Whether `text` is a prefix or a name: one to `most` characters, each an
/// ASCII letter, a digit, `-`, `_`, `.` or `/`.
fn is_written(text: &str, most: usize) -> bool {
    let taken = |character: char| character.is_ascii_alphanumeric() || "-_./".contains(character);
    !text.is_empty() && text.len() <= most && text.chars().all(taken)
}

/// The values of one application in a browser's storage, each kept under its
/// prefix and a name: `editor:draft`.
///
/// Another application of the same origin, or another part of this one, has
/// a prefix of its own, so neither reads what the other keeps, nor clears it.
///
/// ```
/// use lunarlight_parts::{Shelf, Unkept};
///
/// let shelf = Shelf::new("editor")?;
/// assert_eq!(shelf.prefix(), "editor");
/// assert_eq!(shelf.keep("draft", "Dear all,")?, "editor:draft");
/// assert_eq!(shelf.key("api-token"), Err(Unkept::Secret));
/// assert_eq!(shelf.name_of("editor:draft"), Some("draft"));
/// assert_eq!(shelf.name_of("other:draft"), None);
/// # Ok::<(), Unkept>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shelf {
    prefix: String,
}

impl Shelf {
    /// The shelf of `prefix`.
    ///
    /// # Errors
    ///
    /// [`Unkept::Prefix`] where it is written otherwise than a name is, and
    /// [`Unkept::Secret`] where it names a credential.
    pub fn new(prefix: &str) -> Result<Self, Unkept> {
        if !is_written(prefix, MOST_PREFIX) {
            return Err(Unkept::Prefix);
        }
        if names_a_key(prefix) {
            return Err(Unkept::Secret);
        }
        Ok(Self {
            prefix: prefix.to_owned(),
        })
    }

    /// The shelf's prefix.
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The key the value of `name` is kept under.
    ///
    /// A name is refused where one of its words, whole, names a credential,
    /// as `lunarlight-secret` reads a path's segment: `api-token`,
    /// `accessToken` and `keys` are, and `keyboard` and `monkey` hold the
    /// letters alone.
    ///
    /// # Errors
    ///
    /// [`Unkept::Name`] where it is written otherwise than a name is, and
    /// [`Unkept::Secret`] where it names a credential.
    pub fn key(&self, name: &str) -> Result<String, Unkept> {
        if !is_written(name, MOST_NAME) {
            return Err(Unkept::Name);
        }
        if names_a_key(name) {
            return Err(Unkept::Secret);
        }
        Ok(format!("{}{JOINT}{name}", self.prefix))
    }

    /// The key `value` is kept under as `name`, where it is kept.
    ///
    /// # Errors
    ///
    /// Why [`Shelf::key`] refuses the name, and [`Unkept::Long`] where the
    /// value is longer than [`MOST_KEPT`].
    pub fn keep(&self, name: &str, value: &str) -> Result<String, Unkept> {
        let key = self.key(name)?;
        if value.encode_utf16().nth(MOST_KEPT).is_some() {
            return Err(Unkept::Long);
        }
        Ok(key)
    }

    /// The name `key` keeps a value of this shelf under. None where it is
    /// another's, or a name the shelf would refuse, as one an older page
    /// wrote.
    #[must_use]
    pub fn name_of<'a>(&self, key: &'a str) -> Option<&'a str> {
        let name = key
            .strip_prefix(self.prefix.as_str())?
            .strip_prefix(JOINT)?;
        self.key(name).is_ok().then_some(name)
    }
}
