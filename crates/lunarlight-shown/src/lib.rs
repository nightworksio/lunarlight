//! Layer 0, base: text from elsewhere, written so that a terminal or a log
//! shows what it is.
//!
//! A tool prints names and output it did not write: a directory of a
//! repository it scanned, a branch, what a command answered. Printed as they
//! came, a line break in one starts a line that reads as the tool's own, an
//! escape sequence moves the cursor or clears the screen, and a
//! right-to-left override shows a name backwards, so that it reads as
//! another than it is. Every tool that prints such text needs the same
//! small rule, and each that writes it for itself leaves out a different
//! character. It is written here once, where any layer can use it:
//!
//! - [`Shown`]: one value, such as a name or a path, with every control
//!   character and every character that shows as nothing written as its
//!   escape.
//! - [`ShownLines`]: text of several lines, such as the output of a
//!   command, that keeps its own line breaks and nothing else, each line
//!   written as [`Shown`] writes a value.
//!
//! Nothing here prints: each is a `Display`, and the caller writes it where
//! it is read. Where a line ends is the rule of `lunarlight-lines`, so every
//! component counts the same lines.
//!
//! The answers are in `vectors/shown/`, for every implementation that reads
//! them.

#![forbid(unsafe_code)]
// The text is a stranger's, and an overflow in a count of it panics in a
// debug build and wraps in a release one. Nothing here counts: each
// character is written as it comes, and the lint keeps it so.
#![deny(clippy::arithmetic_side_effects)]

use std::fmt::{self, Write as _};
use std::ops::RangeInclusive;

use lunarlight_lines::{Ends, split};

/// The characters that show as nothing and still change what a reader
/// sees, each written as its escape.
///
/// They are the format characters of Unicode that have no mark of their
/// own, and the two separators that end a line without being a line feed.
/// The list is written out, and not asked of a table of Unicode, so that
/// every implementation escapes exactly the same ones.
const INVISIBLE: [RangeInclusive<char>; 12] = [
    // The soft hyphen.
    '\u{ad}'..='\u{ad}',
    // The Arabic letter mark, which turns the direction of text.
    '\u{61c}'..='\u{61c}',
    // The Mongolian vowel separator.
    '\u{180e}'..='\u{180e}',
    // Zero-width spaces and joiners, and the left-to-right and
    // right-to-left marks.
    '\u{200b}'..='\u{200f}',
    // The line and paragraph separators, and the embeddings and overrides
    // that turn the direction of the text after them.
    '\u{2028}'..='\u{202e}',
    // The word joiner, the invisible operators and the isolates.
    '\u{2060}'..='\u{206f}',
    // The byte order mark, a zero-width space anywhere but first.
    '\u{feff}'..='\u{feff}',
    // The interlinear annotation marks.
    '\u{fff9}'..='\u{fffb}',
    // The format controls of Egyptian hieroglyphs.
    '\u{13430}'..='\u{1343f}',
    // The format controls of shorthand.
    '\u{1bca0}'..='\u{1bca3}',
    // The format controls of musical notation.
    '\u{1d173}'..='\u{1d17a}',
    // The tag characters, which spell text nobody sees.
    '\u{e0000}'..='\u{e007f}',
];

/// One value, such as a name or a path, written so that nothing in it acts
/// on the terminal or hides from the reader.
///
/// ```
/// use lunarlight_shown::Shown;
///
/// let name = "invoice\u{202e}fdp.exe\n\u{1b}[2J";
/// assert_eq!(Shown(name).to_string(), r"invoice\u{202e}fdp.exe\n\u{1b}[2J");
/// ```
///
/// # No character acts on the terminal
///
/// A name read from somewhere else, such as a directory in a repository
/// that was scanned, is whatever its author chose. Printed as it came, a
/// line break in it starts a line that reads as the tool's own, an escape
/// sequence moves the cursor, clears the screen or recolours what follows,
/// and a carriage return lets the rest of the name write over the start of
/// the line. So every control character (`U+0000` to `U+001F` and `U+007F`
/// to `U+009F`), line feed and carriage return among them, is written as
/// its escape: `\n`, `\r` and `\t` for those three, and `\u{1b}` and the
/// like for the rest.
///
/// # No character goes unseen
///
/// A character that shows as nothing can still change what is read. A
/// right-to-left override (`U+202E`) shows the text after it backwards, so
/// a value can read as another than it is, and a zero-width space makes two
/// different names look the same. Each of these is written as its escape
/// too, such as `\u{202e}`: the bidirectional controls, the zero-width
/// spaces and joiners, the tag characters and the other format characters
/// of Unicode that have no mark of their own. The cost is that a value
/// which uses one honestly, an emoji joined from several or a word in a
/// script that needs a joiner, shows its parts and the escape between them.
/// Text is shown this way to find out what it is, so that is the side to
/// err on.
///
/// Every other character is written as itself: a combining mark, an accent
/// or an emoji is what the reader sees, and escaping it would hide the
/// value it belongs to. The escapes are those of Rust's
/// [`char::escape_default`], so the same text is written the same way in
/// every language that answers the shared vectors.
///
/// The escape is written as it is, without the padding or the precision a
/// format string asks for. A column of names is lined up by padding
/// `Shown(name).to_string()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a>(pub &'a str);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.0.chars() {
            if escaped(character) {
                write!(f, "{}", character.escape_default())?;
            } else {
                f.write_char(character)?;
            }
        }
        Ok(())
    }
}

/// Text of several lines, such as the output of a command, written so that
/// it keeps its lines and nothing in any of them acts on the terminal or
/// hides from the reader.
///
/// ```
/// use lunarlight_shown::ShownLines;
///
/// let answer = "first\r\nsecond\rthird\u{200b}\n";
/// assert_eq!(ShownLines(answer).to_string(), "first\nsecond\\rthird\\u{200b}\n");
/// ```
///
/// Each line is written as [`Shown`] writes a value, and the lines are
/// joined by `\n`. A line ends at `\n`, and a `\r` before it belongs to
/// the ending, so text written with `\r\n` comes out with `\n` alone. A
/// `\r` that ends the text belongs to the ending too, and is left out. A
/// `\r` anywhere else is a control character like any other, and is
/// escaped, since it would send the cursor back over what the line said.
/// So the line breaks in the output are the text's own and nothing else:
/// every line of it begins where a line of the text began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownLines<'a>(pub &'a str);

impl fmt::Display for ShownLines<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ending = "";
        for line in lines(self.0) {
            f.write_str(ending)?;
            fmt::Display::fmt(&Shown(line), f)?;
            ending = "\n";
        }
        Ok(())
    }
}

impl ShownLines<'_> {
    /// The lines of `text` as this writes them, each without its ending,
    /// for a writer that puts something of its own between them, as a
    /// step's summary puts `<br>`.
    pub fn lines_of(text: &str) -> impl Iterator<Item = &str> {
        lines(text)
    }
}

/// The lines of `text`, each without its ending: a `\n`, and a `\r`
/// before it, which are the ends [`Ends::Newline`] counts. A lone `\r` within
/// a line is a character of it, and is shown as its escape.
///
/// One rule is this function's own: a `\r` that ends `text` is taken as an
/// ending too. What is shown is often cut from something longer, and a text
/// cut between the two bytes of a line end has lost the `\n` and not the
/// line break.
///
/// Text of no lines has one empty line, and text that ends its last line
/// has an empty line after it, so that joining the lines with `\n` gives
/// back every line break.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    split(text, Ends::Newline).map(|line| {
        let last = line.content.end == line.whole.end;
        let content = text.get(line.content).unwrap_or_default();
        match content.strip_suffix('\r') {
            Some(cut) if last => cut,
            _ => content,
        }
    })
}

/// Whether `character` is written as its escape: a control character
/// (`U+0000` to `U+001F` and `U+007F` to `U+009F`), or one of
/// [`INVISIBLE`].
fn escaped(character: char) -> bool {
    character.is_control() || INVISIBLE.iter().any(|range| range.contains(&character))
}

#[cfg(test)]
mod tests {
    use std::fmt::{self, Display, Write};

    use super::{Shown, ShownLines, escaped, lines};

    /// A writer with room for `left` more bytes, which fails past them.
    struct Room {
        left: usize,
    }

    impl Write for Room {
        fn write_str(&mut self, text: &str) -> fmt::Result {
            self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
            Ok(())
        }
    }

    /// Whether `written` fits a writer with room for `room` bytes: a
    /// writer here hands on the error of the writer it was given.
    fn fits(written: &impl Display, room: usize) -> bool {
        write!(Room { left: room }, "{written}").is_ok()
    }

    #[test]
    fn a_value_is_written_as_itself_where_nothing_in_it_is_escaped() {
        for plain in [
            "",
            "src/app",
            "naïve café ✓ \u{a0}",
            "a \"b\" 'c' \\d",
            "e\u{301}",
        ] {
            assert_eq!(Shown(plain).to_string(), plain);
            assert_eq!(ShownLines(plain).to_string(), plain);
        }
    }

    #[test]
    fn every_control_character_of_a_value_is_written_as_its_escape() {
        assert_eq!(
            Shown("a\nb\r\nc\td\0e\u{7}f\u{1b}[31mg\u{7f}h\u{85}i\u{9b}j").to_string(),
            r"a\nb\r\nc\td\u{0}e\u{7}f\u{1b}[31mg\u{7f}h\u{85}i\u{9b}j"
        );
    }

    #[test]
    fn a_character_that_shows_as_nothing_is_written_as_its_escape() {
        assert_eq!(
            Shown("user\u{202e}nimda zero\u{200b}width bom\u{feff} tag\u{e0041} joined\u{200d}")
                .to_string(),
            r"user\u{202e}nimda zero\u{200b}width bom\u{feff} tag\u{e0041} joined\u{200d}"
        );
    }

    #[test]
    fn text_of_several_lines_keeps_them_and_escapes_what_is_in_them() {
        assert_eq!(
            ShownLines("first\r\nsecond\n\u{1b}[2Jthird\rfourth\u{2028}fifth").to_string(),
            "first\nsecond\n\\u{1b}[2Jthird\\rfourth\\u{2028}fifth"
        );
        assert_eq!(ShownLines("ended\n").to_string(), "ended\n");
        assert_eq!(ShownLines("\n\n").to_string(), "\n\n");
        assert_eq!(ShownLines("crlf\r\n\r\n").to_string(), "crlf\n\n");
        assert_eq!(ShownLines("two\r\r\nthree\r").to_string(), "two\\r\nthree");
    }

    #[test]
    fn a_line_ends_at_a_line_feed_with_the_carriage_return_before_it() {
        assert_eq!(lines("").collect::<Vec<_>>(), [""]);
        assert_eq!(lines("a\r\nb\n").collect::<Vec<_>>(), ["a", "b", ""]);
        assert_eq!(lines("a\rb\r").collect::<Vec<_>>(), ["a\rb"]);
        assert_eq!(lines("\r\r\n").collect::<Vec<_>>(), ["\r", ""]);
    }

    #[test]
    fn a_writer_that_fails_stops_the_writing_with_its_error() {
        for shown in ["a\u{1b}b", "a\nb\u{202e}"] {
            let whole = ShownLines(shown).to_string().len();
            for room in 0..whole {
                assert!(!fits(&ShownLines(shown), room), "{shown:?} {room}");
            }
            assert!(fits(&ShownLines(shown), whole));
            let whole = Shown(shown).to_string().len();
            for room in 0..whole {
                assert!(!fits(&Shown(shown), room), "{shown:?} {room}");
            }
            assert!(fits(&Shown(shown), whole));
        }
    }

    #[test]
    fn the_escaped_characters_are_the_listed_ones_and_no_others() {
        let both_ends = [
            ('\u{ad}', '\u{ad}'),
            ('\u{61c}', '\u{61c}'),
            ('\u{180e}', '\u{180e}'),
            ('\u{200b}', '\u{200f}'),
            ('\u{2028}', '\u{202e}'),
            ('\u{2060}', '\u{206f}'),
            ('\u{feff}', '\u{feff}'),
            ('\u{fff9}', '\u{fffb}'),
            ('\u{13430}', '\u{1343f}'),
            ('\u{1bca0}', '\u{1bca3}'),
            ('\u{1d173}', '\u{1d17a}'),
            ('\u{e0000}', '\u{e007f}'),
            // The control characters.
            ('\u{0}', '\u{1f}'),
            ('\u{7f}', '\u{9f}'),
        ];
        let listed = |character: char| {
            both_ends
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&character))
        };
        let mut count = 0_u32;
        for character in '\u{0}'..=char::MAX {
            assert_eq!(escaped(character), listed(character), "{character:?}");
            count += u32::from(escaped(character));
        }
        assert_eq!(
            count,
            1 + 1 + 1 + 5 + 7 + 16 + 1 + 3 + 16 + 4 + 8 + 128 + 32 + 33
        );
        for seen in [
            ' ', '~', '\u{a0}', 'é', '✓', '\u{fe0f}', '\u{202f}', '\u{2027}', '\u{205f}',
        ] {
            assert!(!escaped(seen), "{seen:?}");
        }
    }
}
