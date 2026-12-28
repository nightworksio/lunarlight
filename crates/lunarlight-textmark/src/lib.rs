//! Layer 0, base: a name put around a text so that nothing of it is seen,
//! and the names a text holds read back with where each is.
//!
//! A page shows a sentence, and somebody wants to know which entry of a
//! catalog it is: to take a picture of it for a translator, or to open it
//! from the page. Between the catalog and the page are an application, its
//! templates and a browser, none of which keep track.
//!
//! So the text carries its own name: [`mark`] puts it around the text
//! before the application reads it, in characters that are drawn as
//! nothing, and [`read`] finds it in whatever the page came to.
//!
//! ```
//! use lunarlight_textmark::{mark, read};
//!
//! let marked = mark("Sign in failed", "auth.failed")?;
//! assert_ne!(marked, "Sign in failed");
//!
//! let page = format!("Error: {marked}.");
//! let reading = read(&page);
//! assert_eq!(reading.plain(), "Error: Sign in failed.");
//! let [found] = reading.marks() else { unreachable!() };
//! assert_eq!(found.name(), "auth.failed");
//! assert_eq!(&reading.plain()[found.plain()], "Sign in failed");
//! assert!(found.is_whole());
//! # Ok::<(), lunarlight_textmark::Error>(())
//! ```
//!
//! # How a marker is written
//!
//! A marker is U+200C, the zero width non-joiner, and then tag characters,
//! the invisible twins of ASCII from U+E0020 to U+E007E. As ASCII, the
//! marker before a text is `(`, the name, four characters that check it,
//! and `|`; the one after it is `)`, the same four, and `|`.
//!
//! A byte of the name that is no ASCII sign, or is a space or one of `(`,
//! `)`, `|` and `%`, is `%` and two hexadecimal digits. The check is
//! `OpenPGP`'s CRC-24 of the name in the alphabet of base64url.
//!
//! So an end says which start it closes, a marker that was cut or changed
//! is a [`Fault`] and never another name, and names nest and cross.
//!
//! # What becomes of a marked text
//!
//! - Escaping for HTML, XML, JSON, PHP, PO and YAML and reading it back
//!   leaves a marker as it was, and so do NFC and NFKC, a change of case, a
//!   trim and the folding of white space. NFKC's casefolding, which takes
//!   away what is drawn as nothing, takes it away.
//! - A marker is put within the white space a text begins and ends with, so
//!   that a page folds and drops that space as it does without one.
//! - Neither character is syntax of ICU's messages, MF2, Laravel, `printf`
//!   or i18next. A message that says one of several texts is marked around
//!   each by [`mark_each`].
//! - A text of `n` ASCII signs as its name is longer by `2n + 26` units of
//!   UTF-16, which is what JavaScript's `length` counts, and by `4n + 54`
//!   bytes of UTF-8. A program that cuts a text at a length cuts a marked
//!   one sooner.
//! - A line breaks where it did, and a count of graphemes is one more where
//!   a marker begins the text or follows a line's end, and the same
//!   elsewhere.
//! - A text runs the way it did, from the left or from the right: the
//!   bidirectional algorithm passes over both characters, and so does
//!   `dir="auto"` as it looks for the first letter that has a direction.
//! - A syntax whose placeholder ends where a character is not of a name may
//!   take a marker into the name, as vue-i18n does after a `@:key` at the
//!   end of a text. There the part [`mark_each`] marks ends before it.
//! - The first letter of a text is not its first character. PHP's `ucfirst`
//!   and a style sheet's `::first-letter` do nothing to a marked text.
//!
//! A marker is for a build that is looked at and not one that is shipped: a
//! screen reader or a font may name what it does not know, and a text that
//! is copied takes its name along.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod marker;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod reading;

use std::ops::Range;

pub use error::Error;
pub use reading::{Fault, FaultKind, Mark, Reading, read};

/// The longest name, in bytes of UTF-8. A gettext catalog names a text by
/// its source, which may be a paragraph.
pub const MOST_NAME: usize = 4096;

/// `text` with `name` around it, within the white space it begins and ends
/// with.
///
/// # Errors
///
/// [`Error::NoName`] for a name of nothing, and [`Error::NameTooLong`] for
/// one longer than [`MOST_NAME`].
pub fn mark(text: &str, name: &str) -> Result<String, Error> {
    let mut written = String::new();
    around(text, &markers(name)?, &mut written);
    Ok(written)
}

/// `text` with `name` around each of `parts`, ranges of its bytes, and the
/// rest of it as it is: for a message that says one of several texts, such
/// as `{0} None|[1,*] Some`, whose parts are `None` and `Some`.
///
/// # Errors
///
/// Those of [`mark`], and then [`Error::PartOutOfPlace`] for a part that
/// starts before the one before it ends, that ends before it starts or past
/// the text, or that starts or ends within a character.
pub fn mark_each(text: &str, name: &str, parts: &[Range<usize>]) -> Result<String, Error> {
    let markers = markers(name)?;
    let mut written = String::new();
    let mut at = 0;
    for part in parts {
        // No text is where a part is out of order, past the end or within
        // a character.
        let (Some(before), Some(said)) = (text.get(at..part.start), text.get(part.clone())) else {
            return Err(Error::PartOutOfPlace);
        };
        written.push_str(before);
        around(said, &markers, &mut written);
        at = part.end;
    }
    written.push_str(text.get(at..).unwrap_or_default());
    Ok(written)
}

/// The markers of `name`, the one before a text and the one after it.
fn markers(name: &str) -> Result<(String, String), Error> {
    if name.is_empty() {
        return Err(Error::NoName);
    }
    if name.len() > MOST_NAME {
        return Err(Error::NameTooLong);
    }
    Ok((marker::start(name), marker::end(name)))
}

/// `text` onto `written`, with its markers within the white space around it.
fn around(text: &str, (start, end): &(String, String), written: &mut String) {
    let rest = text.trim_start();
    let said = rest.trim_end();
    written.push_str(text.strip_suffix(rest).unwrap_or_default());
    written.push_str(start);
    written.push_str(said);
    written.push_str(end);
    written.push_str(rest.strip_prefix(said).unwrap_or_default());
}

#[cfg(test)]
mod tables;
/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// text was not marked into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tests;
