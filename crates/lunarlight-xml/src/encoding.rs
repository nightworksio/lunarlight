//! How the bytes of a document are read as its text.

use lunarlight_lines::Decoding;

/// How the bytes of an XML document are read as text, at most `most` of
/// them: as XML 1.0 tells a document's encoding by how it starts, in its
/// appendix F.
///
/// A document is UTF-8, its byte order mark left out, or UTF-16 in the
/// byte order its mark says. A tool that exports UTF-16 without a mark
/// still starts its document with `<`, so `3C 00` and `00 3C` are UTF-16
/// too, with the low or the high byte first. Bytes that are none of these
/// are refused with where they stop being text, and nothing is replaced:
/// a lone surrogate is refused, not read as the replacement character. The
/// bound counts the bytes before they are decoded, and the errors count
/// lines at `\n`, as [`Error`](crate::Error) does.
///
/// The text it reads is what [`parse`](crate::parse) and
/// [`Reader`](crate::Reader) are handed:
///
/// ```
/// use lunarlight_xml::{Options, decoding, parse};
///
/// let bytes = b"\xFF\xFE<\x00a\x00/\x00>\x00";
/// let decoded = decoding(1024 * 1024).decode(bytes).unwrap();
/// let document = parse(decoded.text(), Options::new(128)).unwrap();
/// assert_eq!(document.root().local(), "a");
/// ```
///
/// An encoding the document's declaration names is not read: a document
/// in any encoding but these is refused where its first byte that is not
/// UTF-8 is.
#[must_use]
pub const fn decoding(most: usize) -> Decoding {
    Decoding::new(most)
        .starting_with(b'<')
        .ends(lunarlight_lines::Ends::Newline)
}

#[cfg(test)]
mod tests;
