//! What text says: its references read and its line ends made `\n`.
//!
//! In XML, only XML's own five entities and characters by number are read.
//! Any other name would have to be declared by a document type, which is
//! never read, so nothing a document writes can expand into more than it
//! is. Where the caller lets such a name through, it says what it is
//! written in, or what HTML's name of it says. HTML's names are a fixed
//! list, and each stands for at most two characters.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::str::CharIndices;

use crate::error::{Error, Kind};
#[cfg(feature = "html")]
use crate::html::reference as html_reference;
use crate::name::{continues, is_name, is_space};
use crate::options::Entities;

/// What one reference says: one character, or for a few names two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Said {
    /// How many bytes the reference is written in, its `&` and any `;`
    /// included.
    pub(crate) length: usize,
    pub(crate) first: char,
    pub(crate) second: Option<char>,
}

/// What kind of text is read, which decides what `&` and a space say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Text between tags, where `&` starts a reference, and the entities
    /// XML does not define say what the caller chose.
    Text(Entities),
    /// The inside of a CDATA section, where `&` is itself.
    Literal,
    /// An attribute's value, where a space, a tab or a line's end written as
    /// it is reads as a space (XML 1.0, 3.3.3). One written as a reference
    /// reads as itself. The entities XML does not define say what they do
    /// in text.
    Attribute(Entities),
    /// HTML's text, where `&` starts one of HTML's references or is itself.
    #[cfg(feature = "html")]
    Html,
    /// An HTML attribute's value. Its spaces are what they are, and a
    /// reference without its `;` before `=` or a letter is text.
    #[cfg(feature = "html")]
    HtmlAttribute,
}

impl Mode {
    /// Whether nothing in `raw` reads as anything but itself.
    fn plain(self, raw: &str) -> bool {
        match self {
            Self::Text(_) => !raw.contains(['&', '\r']),
            #[cfg(feature = "html")]
            Self::Html | Self::HtmlAttribute => !raw.contains(['&', '\r']),
            Self::Literal => !raw.contains('\r'),
            Self::Attribute(_) => !raw.contains(['&', '\r', '\n', '\t']),
        }
    }
}

/// What `rest` says first, where `written` is the character it starts
/// with, and how many bytes say it: a reference is one character, or two
/// for a few of HTML's names, and `\r\n` is one.
fn first(rest: &str, written: char, mode: Mode) -> Result<Said, Kind> {
    let one = |length, first| Said {
        length,
        first,
        second: None,
    };
    let mut said = match (written, mode) {
        ('\r', _) if rest.as_bytes().get(1) == Some(&b'\n') => one(2, '\n'),
        ('\r', _) => one(1, '\n'),
        ('&', Mode::Text(entities) | Mode::Attribute(entities)) => reference(rest, entities)?,
        #[cfg(feature = "html")]
        ('&', Mode::Html | Mode::HtmlAttribute) => {
            html_reference(rest, mode == Mode::HtmlAttribute).unwrap_or(one(1, '&'))
        }
        _ => one(written.len_utf8(), written),
    };
    if matches!(mode, Mode::Attribute(_)) && written != '&' && is_space(said.first) {
        said.first = ' ';
    }
    Ok(said)
}

/// What the reference `rest` starts with says, and its length. A reference
/// is read up to the first character that cannot be in one, so a run of `&`
/// without `;` costs a step each rather than a search to the end of the
/// text.
fn reference(rest: &str, entities: Entities) -> Result<Said, Kind> {
    let body = rest.get(1..).unwrap_or_default();
    let length = body
        .find(|char: char| !continues(char) && char != '#')
        .unwrap_or(body.len());
    if !body.get(length..).unwrap_or_default().starts_with(';') {
        return Err(Kind::Syntax);
    }
    let name = body.get(..length).unwrap_or_default();
    let char = match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "apos" => '\'',
        "quot" => '"',
        _ => match name.strip_prefix('#') {
            Some(number) => numbered(number)?,
            None if is_name(name) => {
                #[cfg(feature = "html")]
                if entities == Entities::Html {
                    return Ok(html_named(rest, length.saturating_add(2)));
                }
                return undefined(entities);
            }
            None => return Err(Kind::Syntax),
        },
    };
    Ok(Said {
        length: length.saturating_add(2),
        first: char,
        second: None,
    })
}

/// A reference to an entity XML does not define, kept: its `&` alone, and
/// the rest of it read as the text it is.
const KEPT: Said = Said {
    length: 1,
    first: '&',
    second: None,
};

/// What a reference to an entity XML does not define says as `entities`
/// reads it, where they are not HTML's names: an error, or itself.
fn undefined(entities: Entities) -> Result<Said, Kind> {
    if entities == Entities::Refused {
        Err(Kind::Entity)
    } else {
        Ok(KEPT)
    }
}

/// What the reference to an entity XML does not define, the first `length`
/// bytes of `rest`, says as one of HTML's names, or itself where it is
/// none. HTML's reader also takes a name without its `;`, and a shorter one
/// at the start of a longer name; only what it reads as the whole reference
/// counts here, so `&notit;` is kept and not read as `¬` and `it;`.
#[cfg(feature = "html")]
fn html_named(rest: &str, length: usize) -> Said {
    html_reference(rest, false)
        .filter(|said| said.length == length)
        .unwrap_or(KEPT)
}

/// The character `&#…;` names. Only a lower-case `x` makes it hexadecimal.
/// The parse would take a leading `+` as a sign, and never sees one:
/// [`reference`] ends a reference at it.
fn numbered(number: &str) -> Result<char, Kind> {
    let (digits, radix) = match number.strip_prefix('x') {
        Some(hex) => (hex, 16),
        None => (number, 10),
    };
    u32::from_str_radix(digits, radix)
        .ok()
        .and_then(char::from_u32)
        .filter(|char| is_char(*char))
        .ok_or(Kind::Character)
}

/// Whether XML 1.0 allows `char` in a document: its `Char` production.
///
/// Any other character is refused when it is read, whether it is written as
/// it is or by a reference such as `&#0;`, and [`Escape`](crate::Escape)
/// refuses to write one, since no spelling of it is XML. A caller with text from elsewhere can filter or
/// replace what this refuses before escaping it.
#[must_use]
pub const fn is_char(char: char) -> bool {
    matches!(char, '\t' | '\n' | '\r' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

/// What `raw` says, where `raw` stands at byte `at` of `text`. It is
/// borrowed where nothing in it reads as anything but itself.
pub(crate) fn decode<'t>(
    text: &str,
    raw: &'t str,
    at: usize,
    mode: Mode,
) -> Result<Cow<'t, str>, Error> {
    if mode.plain(raw) {
        return Ok(Cow::Borrowed(raw));
    }
    let mut said = String::with_capacity(raw.len());
    // The walk is over the characters as written, which always ends. A
    // reference or a `\r\n` takes more than one of them, and the ones after
    // its first are passed over.
    let mut next = 0;
    for (from, written) in raw.char_indices() {
        if from < next {
            continue;
        }
        let rest = raw.get(from..).unwrap_or_default();
        let one = first(rest, written, mode)
            .map_err(|kind| Error::new(kind, text, at.saturating_add(from)))?;
        said.push(one.first);
        said.extend(one.second);
        next = from.saturating_add(one.length);
    }
    Ok(Cow::Owned(said))
}

/// What `raw` says as HTML's text, or as an attribute's value where
/// `attribute` is set. HTML refuses no reference, so nothing here fails.
#[cfg(feature = "html")]
pub(crate) fn html(raw: &str, attribute: bool) -> Cow<'_, str> {
    let mode = if attribute {
        Mode::HtmlAttribute
    } else {
        Mode::Html
    };
    if mode.plain(raw) {
        return Cow::Borrowed(raw);
    }
    Cow::Owned(Chars::new(raw, 0, mode).map(|(_, char)| char).collect())
}

/// What the inside of a CDATA section says: itself, with its line ends made
/// `\n`. Nothing in it is a reference, so nothing in it can be refused.
pub(crate) fn literal(raw: &str) -> Cow<'_, str> {
    if Mode::Literal.plain(raw) {
        Cow::Borrowed(raw)
    } else {
        Cow::Owned(raw.replace("\r\n", "\n").replace('\r', "\n"))
    }
}

/// Each character a text says, with the bytes that say it.
///
/// One of the few HTML references that says two characters gives the first
/// with the bytes of the reference, and the second with no bytes, where the
/// reference ends.
#[derive(Clone)]
pub struct Chars<'t> {
    raw: &'t str,
    written: CharIndices<'t>,
    next: usize,
    at: usize,
    mode: Mode,
    second: Option<char>,
}

impl<'t> Chars<'t> {
    pub(crate) fn new(raw: &'t str, at: usize, mode: Mode) -> Self {
        Self {
            raw,
            written: raw.char_indices(),
            next: 0,
            at,
            mode,
            second: None,
        }
    }
}

impl fmt::Debug for Chars<'_> {
    /// Where the text it reads is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let end = self.at.saturating_add(self.raw.len());
        f.debug_struct("Chars")
            .field("inner", &(self.at..end))
            .finish_non_exhaustive()
    }
}

impl Iterator for Chars<'_> {
    type Item = (Range<usize>, char);

    fn next(&mut self) -> Option<Self::Item> {
        let next = self.next;
        if let Some(second) = self.second.take() {
            let end = self.at.saturating_add(next);
            return Some((end..end, second));
        }
        let (from, written) = self.written.find(|(from, _)| *from >= next)?;
        let rest = self.raw.get(from..)?;
        // The text was read when its document was, so nothing in it fails.
        let said = first(rest, written, self.mode).ok()?;
        self.next = from.saturating_add(said.length);
        self.second = said.second;
        let start = self.at.saturating_add(from);
        Some((start..start.saturating_add(said.length), said.first))
    }
}

#[cfg(test)]
mod tests;
