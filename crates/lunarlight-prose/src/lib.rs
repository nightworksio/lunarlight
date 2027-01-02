//! Layer 2, engines: whether a text is prose or a token.
//!
//! A tool that reads the texts of a program meets two sorts. Some are
//! written for a person: a label, a sentence, a message. The others are
//! written for a machine and only look like text: a URL, a path, the name
//! of a key, a list of class names, a date pattern.
//!
//! A review of copy, a check of accessible names and a linter of log
//! messages each want the first sort and must pass over the second, and
//! each that writes the rule for itself forgets a different token. It is
//! written here once:
//!
//! - [`kind`] says what one text is, as a [`Kind`]: `Prose`, `Url`, `Email`,
//!   `Path`, `Identifier` with its [`Style`], `CssClasses`, `Number`,
//!   `Color`, `Pattern` with its [`PatternKind`], `Mime`, `Regex`,
//!   `Symbol`, `Blank` or `Other`.
//! - [`Thresholds`] says how many letters and words make prose of a text
//!   that is no token: two letters, one word and half the characters
//!   letters, unless the caller sets them.
//!
//! The kinds are asked in one order and the first that fits is the answer,
//! so a text that fits two has one answer everywhere: `image/logo.png` is
//! a media type, `/usr/bin/` is a path, `btn-a` is an identifier and
//! `btn-a btn-b` is class names.
//!
//! [`Kind::Other`] is the answer for a text that fits no kind and is too
//! short to call prose, such as `x`. The reader is not sure, and says so.
//!
//! Some answers nothing but a dictionary could better. A hyphenated word
//! is an identifier in kebab case (`well-known`), a brand written in two
//! cases is one in camel or Pascal case (`JavaScript`), and a lower-case
//! phrase half of whose words are hyphenated is class names
//! (`sign-in required`).
//!
//! Only the first [`MOST_READ`] bytes of a text are read, and each reader
//! passes over them a fixed number of times, so a hostile text costs no
//! more than its length. No regular expression engine is used.
//!
//! A URL is read by `lunarlight-url`, and the words of a name are found by
//! `lunarlight-named`. Letters, digits and white space are Unicode's, so
//! a sentence in any script is prose.
//!
//! The answers are in `vectors/prose/`, for every implementation that
//! reads them.

#![forbid(unsafe_code)]
// The text is a stranger's, and an overflow in a count of it panics in a
// debug build and wraps in a release one, so each sum is saturating.
#![deny(clippy::arithmetic_side_effects)]

mod address;
mod classes;
mod color;
mod cursor;
mod identifier;
mod mime;
mod number;
mod path;
mod pattern;
mod regex;
mod written;

#[cfg(test)]
mod tables;
#[cfg(test)]
mod tests;

/// How many bytes of a text are read: 16 KiB.
///
/// A label, a sentence or a token is far shorter, and what a longer text
/// is shows in its first part. The bound is what keeps the cost of a
/// hostile text in proportion to this number and not to its length.
pub const MOST_READ: usize = 16 * 1024;

/// What a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// Text written for a person: it is no token, and it meets the
    /// [`Thresholds`].
    Prose,
    /// An absolute URL, or one that starts at its host, `//host/path`.
    Url,
    /// An email address, `name@example.com`.
    Email,
    /// A path of a file system: `/a/b`, `./x`, `C:\x`, `a/b.ext`.
    Path,
    /// A name of code, in the style it is written in.
    Identifier(Style),
    /// The class names of a style sheet, `btn btn-primary`.
    CssClasses,
    /// A number, with its sign, its exponent and its unit: `-1,5`, `50%`,
    /// `12 px`, `1e10`; or one of code in another base, `0xFF`.
    Number,
    /// A colour in hex, as a style sheet writes one: `#fff`, `#ffffff80`.
    Color,
    /// A pattern a value is written by.
    Pattern(PatternKind),
    /// A media type, `text/html; charset=utf-8`.
    Mime,
    /// A regular expression, `/^a+$/i` or `^\d{4}$`.
    Regex,
    /// Marks alone: no letter and no digit.
    Symbol,
    /// Nothing, or white space alone.
    Blank,
    /// No token, and too little to call prose: `x`. The reader is not
    /// sure.
    Other,
}

impl Kind {
    /// The kind's name, as the vectors and a configuration write it. An
    /// identifier of any style is `identifier`, and a pattern of either
    /// kind is `pattern`.
    ///
    /// ```
    /// use lunarlight_prose::{Kind, Style};
    ///
    /// assert_eq!(Kind::CssClasses.name(), "css_classes");
    /// assert_eq!(Kind::Identifier(Style::Camel).name(), "identifier");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Prose => "prose",
            Self::Url => "url",
            Self::Email => "email",
            Self::Path => "path",
            Self::Identifier(_) => "identifier",
            Self::CssClasses => "css_classes",
            Self::Number => "number",
            Self::Color => "color",
            Self::Pattern(_) => "pattern",
            Self::Mime => "mime",
            Self::Regex => "regex",
            Self::Symbol => "symbol",
            Self::Blank => "blank",
            Self::Other => "other",
        }
    }
}

/// The style an identifier is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Style {
    /// `user_id`: lower case, joined by `_`.
    Snake,
    /// `USER_ID`: upper case, joined by `_`.
    Screaming,
    /// `user-id`: lower case, joined by `-`.
    Kebab,
    /// `userId`: words told by their case, the first in lower case.
    Camel,
    /// `UserId`: words told by their case, the first in upper case.
    Pascal,
    /// `auth.failed`: names with a dot between them, as the key of a
    /// message or a setting is written.
    Dotted,
}

impl Style {
    /// The style's name, as the vectors and a configuration write it.
    ///
    /// ```
    /// use lunarlight_prose::Style;
    ///
    /// assert_eq!(Style::Screaming.name(), "screaming");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Snake => "snake",
            Self::Screaming => "screaming",
            Self::Kebab => "kebab",
            Self::Camel => "camel",
            Self::Pascal => "pascal",
            Self::Dotted => "dotted",
        }
    }
}

/// What a pattern writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PatternKind {
    /// A date or a time: `%Y-%m-%d` of `strftime`, `yyyy-MM-dd` of ICU and
    /// Java, `Y-m-d H:i` of PHP.
    Date,
    /// The arguments of printf: `%s %d`, `%1$s`.
    Printf,
}

impl PatternKind {
    /// The pattern kind's name, as the vectors and a configuration write
    /// it.
    ///
    /// ```
    /// use lunarlight_prose::PatternKind;
    ///
    /// assert_eq!(PatternKind::Printf.name(), "printf");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::Printf => "printf",
        }
    }
}

/// How much of a text that is no token makes it prose.
///
/// Each is a least: a text is prose where it meets all three, and
/// [`Kind::Other`] where it misses one. They are asked only of a text that
/// fits no other kind, so none of them makes a URL prose.
///
/// ```
/// use lunarlight_prose::{Kind, Thresholds, kind};
///
/// let sentences = Thresholds {
///     least_words: 3,
///     ..Thresholds::new()
/// };
/// assert_eq!(kind("Save", &Thresholds::new()), Kind::Prose);
/// assert_eq!(kind("Save", &sentences), Kind::Other);
/// assert_eq!(kind("Save your work", &sentences), Kind::Prose);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    /// The fewest letters, of any script.
    pub least_letters: u32,
    /// The fewest words: runs of characters between white space that hold
    /// a letter.
    pub least_words: u32,
    /// The least share of the characters that are letters, from 0 to 1,
    /// white space left out of the count. A share that is not a number is
    /// met by no text.
    pub least_letter_share: f64,
}

impl Thresholds {
    /// Two letters, one word, and half the characters letters: a label of
    /// one word is prose, and one letter or a run of digits and marks with
    /// a letter in it is not.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            least_letters: 2,
            least_words: 1,
            least_letter_share: 0.5,
        }
    }
}

impl Default for Thresholds {
    fn default() -> Self {
        Self::new()
    }
}

/// What `text` is: the first kind it fits, in this order.
///
/// 1. [`Kind::Blank`]: nothing, or white space alone.
/// 2. [`Kind::Url`]: an absolute URL, or `//host/…`.
/// 3. [`Kind::Email`]: an address.
/// 4. [`Kind::Mime`]: a media type whose type IANA registers, so
///    `image/logo.png` is one and `src/logo.png` is a path.
/// 5. [`Kind::Path`]: so `/usr/bin/` is a path and no regular expression.
/// 6. [`Kind::Number`].
/// 7. [`Kind::Color`].
/// 8. [`Kind::Pattern`]: printf's before a date's.
/// 9. [`Kind::Regex`].
/// 10. [`Kind::CssClasses`]: so `btn-a btn-b` is class names, and `btn-a`
///     alone is an identifier.
/// 11. [`Kind::Identifier`]: two words or more, or one word with an
///     underscore before or after it, so `Save` is none and `_private` is
///     one.
/// 12. [`Kind::Symbol`]: no letter and no digit.
/// 13. [`Kind::Prose`], where the text meets `thresholds`.
/// 14. [`Kind::Other`].
///
/// White space around the text is not part of it, and only its first
/// [`MOST_READ`] bytes are read.
///
/// ```
/// use lunarlight_prose::{Kind, PatternKind, Style, Thresholds, kind};
///
/// let thresholds = Thresholds::new();
/// assert_eq!(kind("Save changes", &thresholds), Kind::Prose);
/// assert_eq!(kind("https://example.com/a", &thresholds), Kind::Url);
/// assert_eq!(kind("user_id", &thresholds), Kind::Identifier(Style::Snake));
/// assert_eq!(kind("yyyy-MM-dd", &thresholds), Kind::Pattern(PatternKind::Date));
/// assert_eq!(kind("#ff8800", &thresholds), Kind::Color);
/// assert_eq!(kind("0xFF", &thresholds), Kind::Number);
/// assert_eq!(kind("x", &thresholds), Kind::Other);
/// ```
#[must_use]
pub fn kind(text: &str, thresholds: &Thresholds) -> Kind {
    let text = head(text).trim();
    if text.is_empty() {
        Kind::Blank
    } else if address::is_url(text) {
        Kind::Url
    } else if address::is_email(text) {
        Kind::Email
    } else if mime::is_mime(text) {
        Kind::Mime
    } else if path::is_path(text) {
        Kind::Path
    } else if number::is_number(text) {
        Kind::Number
    } else if color::is_color(text) {
        Kind::Color
    } else if let Some(pattern) = pattern::pattern(text) {
        Kind::Pattern(pattern)
    } else if regex::is_regex(text) {
        Kind::Regex
    } else if classes::is_css_classes(text) {
        Kind::CssClasses
    } else if let Some(style) = identifier::style(text) {
        Kind::Identifier(style)
    } else if written::is_symbol(text) {
        Kind::Symbol
    } else if written::is_prose(text, thresholds) {
        Kind::Prose
    } else {
        Kind::Other
    }
}

/// The first [`MOST_READ`] bytes of `text`, without the character the bound
/// falls inside of.
///
/// A character is four bytes at most, so it ends at the bound or within the
/// three bytes before it, and the longest cut that is a text is the answer.
fn head(text: &str) -> &str {
    let bound = text.len().min(MOST_READ);
    (0..=3)
        .find_map(|back| text.get(..bound.saturating_sub(back)))
        .unwrap_or_default()
}
