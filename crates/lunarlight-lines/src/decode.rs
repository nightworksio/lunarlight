//! Text from bytes: UTF-8, UTF-16 in either byte order, or Windows-1252.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use crate::place::Place;
use crate::position::Unit;
use crate::split::{Ends, line_of};

mod error;

pub use error::{DecodeError, DecodeKind};

/// The byte order mark of UTF-8, which some tools open a file with.
const UTF8_MARK: &[u8] = b"\xEF\xBB\xBF";

/// The byte order mark of UTF-16 with its low byte first.
const UTF16LE_MARK: &[u8] = b"\xFF\xFE";

/// The byte order mark of UTF-16 with its high byte first.
const UTF16BE_MARK: &[u8] = b"\xFE\xFF";

/// What the bytes `0x80` to `0x9F` are in Windows-1252, where ISO-8859-1
/// has control characters. WHATWG's encoding standard leaves no byte
/// undefined: the five that Microsoft's own table leaves out, `0x81`,
/// `0x8D`, `0x8F`, `0x90` and `0x9D`, are the control characters of the
/// same number, as every browser reads them.
const WINDOWS_1252: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// The character `byte` is in Windows-1252, as WHATWG's encoding standard
/// reads it.
///
/// Every byte is a character: below `0x80` it is ASCII, from `0xA0` the
/// character of the same number, as in ISO-8859-1, and between them the
/// table of Windows-1252, whose five gaps are the control characters of
/// their number. It is also what HTML's `&#150;` means, which is why a
/// reader of HTML asks it too.
///
/// ```
/// use lunarlight_lines::windows_1252;
///
/// assert_eq!(windows_1252(b'a'), 'a');
/// assert_eq!(windows_1252(0x80), '€');
/// assert_eq!(windows_1252(0x81), '\u{81}');
/// assert_eq!(windows_1252(0xE9), 'é');
/// ```
#[must_use]
pub fn windows_1252(byte: u8) -> char {
    byte.checked_sub(0x80)
        .and_then(|high| WINDOWS_1252.get(usize::from(high)))
        .map_or(char::from(byte), |mapped| *mapped)
}

/// The encoding a text was read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Encoding {
    /// UTF-8.
    Utf8,
    /// UTF-16 with the low byte of each code unit first.
    Utf16Le,
    /// UTF-16 with the high byte of each code unit first.
    Utf16Be,
    /// Windows-1252, a byte to a character, as WHATWG's encoding standard
    /// reads it: see [`windows_1252`].
    Windows1252,
}

impl Encoding {
    /// Its name as WHATWG's encoding standard writes it, in lower case:
    /// `utf-8`, `utf-16le`, `utf-16be` or `windows-1252`. What a vector
    /// expects, and what a header or a declaration names it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf16Le => "utf-16le",
            Self::Utf16Be => "utf-16be",
            Self::Windows1252 => "windows-1252",
        }
    }

    /// How many bytes of this encoding the UTF-8 character that begins
    /// with `byte` was read from. A character counts at its first byte, so
    /// a byte that continues one counts none.
    fn weight(self, byte: u8) -> usize {
        match self {
            Self::Utf8 => 1,
            Self::Utf16Le | Self::Utf16Be => Unit::Utf16.weight(byte).saturating_mul(2),
            Self::Windows1252 => Unit::Char.weight(byte),
        }
    }
}

/// `utf-8`, as [`Encoding::name`] writes it.
impl fmt::Display for Encoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// How bytes are read as text: how many are read at most, and which
/// encodings they may be in.
///
/// A file from another tool says what it is written in only by how it
/// starts, if at all. So a reading looks, in this order:
///
/// 1. At how many bytes there are. More than the bound are refused before
///    one of them is decoded, so the bound holds whatever the text would
///    decode into: UTF-16 grows by half as UTF-8, and Windows-1252 up to
///    three times.
/// 2. At a byte order mark of UTF-16, `FF FE` or `FE FF`, where
///    [`utf16`](Self::utf16) asks for it. The mark decides: what follows
///    it is UTF-16 in that byte order, or is refused.
/// 3. At the first character a format starts with, where
///    [`starting_with`](Self::starting_with) names one: XML starts with
///    `<`, so `3C 00` is UTF-16 with the low byte first and `00 3C` with the
///    high byte first, though neither has a mark.
/// 4. At whether the bytes are UTF-8. If they are, they are read as that,
///    a byte order mark of UTF-8 they open with left out of the text.
/// 5. At whether the caller reads old exports: with
///    [`windows_1252`](Self::windows_1252), bytes that are not UTF-8 are
///    read as Windows-1252, every one of them, a mark of UTF-8 they open
///    with included, since bytes that are not UTF-8 were not written as
///    UTF-8. Every byte is a character there, so the name of a
///    counterparty stays a name rather than marks of what could not be
///    read, and every language reads the file into the same text. A file
///    has one encoding: one stray byte reads the whole file as
///    Windows-1252, never a part of it.
///
/// Bytes that are none of these are refused. Nothing is ever replaced: a
/// byte that is not UTF-8, or half of a UTF-16 surrogate pair without its
/// other half, is a [`DecodeError`] that says where it is, never the
/// replacement character, so text read here and written back is the text
/// that was sent.
///
/// ```
/// use lunarlight_lines::{Decoding, Encoding};
///
/// let utf16 = b"\xFF\xFEa\x00\xE9\x00";
/// let decoded = Decoding::new(64).utf16().decode(utf16).unwrap();
/// assert_eq!((decoded.text(), decoded.encoding()), ("aé", Encoding::Utf16Le));
///
/// let exported = Decoding::new(64).windows_1252().decode(b"Caf\xE9 \x80 5").unwrap();
/// assert_eq!(exported.text(), "Café € 5");
///
/// let refused = Decoding::new(64).decode(b"a\nb\xFF").unwrap_err();
/// assert_eq!((refused.kind(), refused.at(), refused.line()), ("not_utf8", Some(3), Some(2)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decoding {
    most: usize,
    ends: Ends,
    utf16: bool,
    first: Option<u8>,
    windows_1252: bool,
}

impl Decoding {
    /// At most `most` bytes, counted before they are decoded, read as
    /// UTF-8. There is no default: how long a text may be is the reader's
    /// to say, and the same bound means a different length of text in each
    /// encoding.
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            ends: Ends::All,
            utf16: false,
            first: None,
            windows_1252: false,
        }
    }

    /// Bytes that open with a byte order mark of UTF-16 are UTF-16 in its
    /// byte order. Off unless set: a reader of a format that is never
    /// UTF-16 reads `FF FE` as what it is not.
    #[must_use]
    pub const fn utf16(self) -> Self {
        Self {
            utf16: true,
            ..self
        }
    }

    /// The format's text starts with the ASCII character `first`, so bytes
    /// that open with it and a zero are UTF-16 even without a mark: `first`
    /// and then `00` with the low byte first, `00` and then `first` with
    /// the high byte first. It reads UTF-16 by its mark too, as
    /// [`utf16`](Self::utf16) does.
    ///
    /// Only a character that is ASCII and not NUL tells anything, since only
    /// it is one byte and a zero in UTF-16; any other byte is not looked
    /// for. A format that may start with something else, as XML may start
    /// with a space, is UTF-16 by this only where it starts with `first`.
    #[must_use]
    pub const fn starting_with(self, first: u8) -> Self {
        let told = first != 0 && first.is_ascii();
        Self {
            utf16: true,
            first: if told { Some(first) } else { None },
            ..self
        }
    }

    /// Bytes that are not UTF-8, and open with no mark of UTF-16 that is
    /// read, are read as Windows-1252, as WHATWG's encoding standard reads
    /// it. Off unless set: a reader that takes them reads text no reader
    /// can tell from what was meant, and only a format whose old files are
    /// Windows-1252, as a bank's exports often are, gains by it.
    #[must_use]
    pub const fn windows_1252(self) -> Self {
        Self {
            windows_1252: true,
            ..self
        }
    }

    /// The line ends a refusal counts its line by. [`Ends::All`] unless
    /// set; a reader whose own errors count lines otherwise sets its own,
    /// so that a file has one count of its lines whichever reader finds
    /// the fault.
    #[must_use]
    pub const fn ends(self, ends: Ends) -> Self {
        Self { ends, ..self }
    }

    /// The most bytes it reads.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// `bytes` read as text, as the steps of [`Decoding`] say.
    ///
    /// UTF-8 is borrowed, and only text read from another encoding is
    /// written anew, which is a bounded multiple of the bytes: at most
    /// three times as many.
    ///
    /// # Errors
    ///
    /// A [`DecodeError`] of kind [`TooLarge`](DecodeKind::TooLarge) when
    /// there are more than [`most`](Self::most) bytes,
    /// [`NotUtf8`](DecodeKind::NotUtf8) when bytes read as UTF-8 are not,
    /// [`LoneSurrogate`](DecodeKind::LoneSurrogate) for half of a UTF-16
    /// surrogate pair without its other half, and
    /// [`OddLength`](DecodeKind::OddLength) for UTF-16 whose last byte is
    /// half a code unit. Each but the first says where, at the first fault.
    pub fn decode<'b>(&self, bytes: &'b [u8]) -> Result<Decoded<'b>, DecodeError> {
        if bytes.len() > self.most {
            return Err(DecodeError::new(
                DecodeKind::TooLarge { most: self.most },
                None,
            ));
        }
        if let Some((encoding, mark)) = self.utf16_of(bytes) {
            return self.utf16_from(bytes, encoding, mark);
        }
        let mark = if bytes.starts_with(UTF8_MARK) {
            UTF8_MARK.len()
        } else {
            0
        };
        let body = bytes.get(mark..).unwrap_or_default();
        match std::str::from_utf8(body) {
            Ok(text) => Ok(Decoded {
                text: Cow::Borrowed(text),
                encoding: Encoding::Utf8,
                mark,
            }),
            Err(_) if self.windows_1252 => Ok(Decoded {
                text: Cow::Owned(bytes.iter().map(|byte| windows_1252(*byte)).collect()),
                encoding: Encoding::Windows1252,
                mark: 0,
            }),
            Err(error) => {
                let read = error.valid_up_to();
                let place = self.place(utf8_start(body), mark.saturating_add(read));
                Err(DecodeError::new(DecodeKind::NotUtf8, Some(place)))
            }
        }
    }

    /// The byte order and the length of the mark of UTF-16 that `bytes`
    /// open with, or that their first character tells, where either is
    /// read.
    fn utf16_of(&self, bytes: &[u8]) -> Option<(Encoding, usize)> {
        if !self.utf16 {
            return None;
        }
        if bytes.starts_with(UTF16LE_MARK) {
            return Some((Encoding::Utf16Le, UTF16LE_MARK.len()));
        }
        if bytes.starts_with(UTF16BE_MARK) {
            return Some((Encoding::Utf16Be, UTF16BE_MARK.len()));
        }
        let first = self.first?;
        match bytes {
            [low, 0, ..] if *low == first => Some((Encoding::Utf16Le, 0)),
            [0, high, ..] if *high == first => Some((Encoding::Utf16Be, 0)),
            _ => None,
        }
    }

    /// `bytes` after a mark of `mark` bytes, read as UTF-16 in the byte
    /// order of `encoding`.
    fn utf16_from<'b>(
        &self,
        bytes: &[u8],
        encoding: Encoding,
        mark: usize,
    ) -> Result<Decoded<'b>, DecodeError> {
        let body = bytes.get(mark..).unwrap_or_default();
        let (pairs, odd) = body.as_chunks::<2>();
        let unit = match encoding {
            Encoding::Utf16Be => u16::from_be_bytes,
            _ => u16::from_le_bytes,
        };
        let mut text = String::with_capacity(body.len());
        // How many bytes of the body the text so far was read from.
        let mut read = 0_usize;
        for character in char::decode_utf16(pairs.iter().map(|pair| unit(*pair))) {
            let Ok(character) = character else {
                let place = self.place(&text, mark.saturating_add(read));
                return Err(DecodeError::new(DecodeKind::LoneSurrogate, Some(place)));
            };
            text.push(character);
            read = read.saturating_add(character.len_utf16().saturating_mul(2));
        }
        if !odd.is_empty() {
            let place = self.place(&text, mark.saturating_add(read));
            return Err(DecodeError::new(DecodeKind::OddLength, Some(place)));
        }
        Ok(Decoded {
            text: Cow::Owned(text),
            encoding,
            mark,
        })
    }

    /// The place of a fault at byte `at` of the bytes, after `before` was
    /// read from them: the line is the one the text read so far ends on.
    fn place(&self, before: &str, at: usize) -> Place {
        Place::at(at, line_of(before, self.ends, before.len()))
    }
}

/// Text read from bytes, with the encoding it was read in and the way back
/// to the bytes.
///
/// A reader of the text finds a fault, or holds a line to a bound, in the
/// text; [`source_offset`](Self::source_offset) and
/// [`source_len`](Self::source_len) say where that is in the bytes, and
/// how many it took, without a second copy of either.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Decoded<'b> {
    text: Cow<'b, str>,
    encoding: Encoding,
    /// How many bytes the byte order mark took, which are not in the text.
    mark: usize,
}

impl<'b> Decoded<'b> {
    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text, borrowed from the bytes where they were UTF-8.
    #[must_use]
    pub fn into_text(self) -> Cow<'b, str> {
        self.text
    }

    /// The encoding the bytes were read in.
    #[must_use]
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Whether the bytes opened with a byte order mark, which the text
    /// leaves out. A writer that puts the text back writes one again.
    #[must_use]
    pub const fn marked(&self) -> bool {
        self.mark > 0
    }

    /// How many of the bytes the part `range` of the text was read from.
    ///
    /// A character counts where it begins, so a range that starts or ends
    /// inside one counts it whole or not at all, and a range past the end
    /// of the text counts up to the end. A reader that holds each line to a
    /// bound of bytes counts the bytes that were sent, and not what they
    /// decode into:
    ///
    /// ```
    /// use lunarlight_lines::{Decoding, Ends, split};
    ///
    /// let decoded = Decoding::new(64).utf16().decode(b"\xFF\xFEa\x00\n\x00b\x00").unwrap();
    /// let sent: Vec<usize> = split(decoded.text(), Ends::All)
    ///     .map(|line| decoded.source_len(line.whole))
    ///     .collect();
    /// assert_eq!(sent, [4, 2]);
    /// ```
    #[must_use]
    pub fn source_len(&self, range: Range<usize>) -> usize {
        let length = self.text.len();
        let part = range.start.min(length)..range.end.min(length);
        let bytes = self.text.as_bytes().get(part).unwrap_or_default();
        let encoding = self.encoding;
        // Each character is read from at most four bytes, and the text is
        // in memory, so the sum never passes `usize::MAX`.
        bytes.iter().fold(0_usize, |sum, byte| {
            sum.saturating_add(encoding.weight(*byte))
        })
    }

    /// The byte of the bytes that the byte `offset` of the text was read
    /// from, its byte order mark counted: where a reader of the text says
    /// a fault is in the file that was sent.
    ///
    /// An offset inside a character is where the bytes of the character
    /// end, and one past the end of the text the end of the bytes. It reads
    /// the text up to the offset, so it is for one question about it.
    #[must_use]
    pub fn source_offset(&self, offset: usize) -> usize {
        self.mark.saturating_add(self.source_len(0..offset))
    }
}

/// Says how long the text is and what it was read in, and never what it
/// says: a text may hold anything its author wrote, a credential included.
impl fmt::Debug for Decoded<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoded")
            .field("bytes", &self.text.len())
            .field("encoding", &self.encoding)
            .field("marked", &self.marked())
            .finish_non_exhaustive()
    }
}

/// The longest start of `bytes` that is UTF-8: where the bytes are not all
/// text, a fault's line is counted in the text before the first that is
/// not.
pub(crate) fn utf8_start(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => bytes
            .get(..error.valid_up_to())
            .and_then(|valid| std::str::from_utf8(valid).ok())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests;
