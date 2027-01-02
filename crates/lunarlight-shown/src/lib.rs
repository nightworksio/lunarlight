//! Layer 0, base: text from elsewhere, written so that a terminal or a log
//! shows what it is.
//!
//! A tool prints names and output it did not write: a directory of a
//! repository it scanned, a branch, what a command answered. Printed as they
//! came, a line break in one starts a line that reads as the tool's own, an
//! escape sequence moves the cursor or clears the screen, and a
//! right-to-left override shows a name backwards, so that it reads as
//! another than it is.
//!
//! Every tool that prints such text needs the same small rule, and each
//! that writes it for itself leaves out a different character. It is
//! written here once, where any layer can use it:
//!
//! - [`Shown`]: one value, such as a name or a path, with every control
//!   character and every character that shows as nothing written as its
//!   escape, and a backslash as two, so that no text reads as an escape.
//! - [`ShownLines`]: text of several lines, such as the output of a
//!   command, that keeps its own line breaks and nothing else, each line
//!   written as [`Shown`] writes a value.
//! - [`ShownBytes`]: bytes that should be text and need not be, as a file's
//!   name is, each byte that is no text written as `\xff` is.
//! - [`shown_within`] and [`wrapped`]: a value cut to a number of columns
//!   with an ellipsis, and text of several lines wrapped to one, each in
//!   bytes and escaped as the others are. [`Cut`] cuts one in the middle,
//!   or with another mark, and [`wrapped_whole`] leaves a word wider than a
//!   line whole. `lunarlight-unicode`'s
//!   [`columns`](lunarlight_unicode::columns) is how many a text takes, for
//!   a table lined up.
//! - [`is_format`] and [`is_invisible`]: the one list of the characters
//!   that show as nothing, the format characters of Unicode alone and with
//!   the two that end a line and the blanks that are no format characters,
//!   for a component that drops them or escapes them otherwise, as a CI's
//!   log drops them.
//! - [`is_default_ignorable`]: Unicode's own list of what a reader may pass
//!   over, every variation selector among them, for a caller that refuses
//!   such a character in a name. Nothing here escapes by it, as a selector
//!   is ordinary in an emoji.
//!
//! Nothing here prints: each is a `Display` or a text, and the caller writes
//! it where it is read. Where a line ends is the rule of `lunarlight-lines`,
//! so every component counts the same lines.
//!
//! The answers are in `vectors/shown/`, for every implementation that reads
//! them.

#![forbid(unsafe_code)]
// The text is a stranger's, and an overflow in a count of it panics in a
// debug build and wraps in a release one. Only columns are counted here,
// by sums that stop at the largest number.
#![deny(clippy::arithmetic_side_effects)]

mod fit;

use std::fmt::{self, Write as _};
use std::ops::RangeInclusive;

use lunarlight_lines::{Ends, split};

pub use fit::{Cut, ELLIPSIS, LEAST_COLUMNS, ShownBytes, shown_within, wrapped, wrapped_whole};

/// The format characters of Unicode 16 (general category `Cf`), which show
/// as nothing or shape the characters around them, each listed with what it
/// does.
///
/// The list is written out, and not asked of a table of Unicode, so that
/// every implementation, in every language and at every version of Unicode
/// it ships, counts exactly the same ones. Two code points in it are not
/// assigned yet, `U+2065` among the isolates and those of the tag block
/// around its characters. A font shows each as nothing, and what a later
/// Unicode assigns there belongs with the characters beside it.
const FORMAT: [RangeInclusive<char>; 19] = [
    // The soft hyphen.
    '\u{ad}'..='\u{ad}',
    // The Arabic number signs and marks, which stretch beneath or above the
    // digits after them, so that the digits read as part of the sign.
    '\u{600}'..='\u{605}',
    // The Arabic letter mark, which turns the direction of text.
    '\u{61c}'..='\u{61c}',
    // The Arabic ends of ayah, the Syriac abbreviation mark and the Arabic
    // pound and piastre marks, which each span the digits or the letters
    // after them.
    '\u{6dd}'..='\u{6dd}',
    '\u{70f}'..='\u{70f}',
    '\u{890}'..='\u{891}',
    '\u{8e2}'..='\u{8e2}',
    // The Mongolian vowel separator.
    '\u{180e}'..='\u{180e}',
    // Zero-width spaces and joiners, and the left-to-right and
    // right-to-left marks.
    '\u{200b}'..='\u{200f}',
    // The embeddings and overrides that turn the direction of the text
    // after them.
    '\u{202a}'..='\u{202e}',
    // The word joiner, the invisible operators and the isolates.
    '\u{2060}'..='\u{206f}',
    // The byte order mark, a zero-width space anywhere but first.
    '\u{feff}'..='\u{feff}',
    // The interlinear annotation marks.
    '\u{fff9}'..='\u{fffb}',
    // The Kaithi number signs, which span the digits after them.
    '\u{110bd}'..='\u{110bd}',
    '\u{110cd}'..='\u{110cd}',
    // The format controls of Egyptian hieroglyphs.
    '\u{13430}'..='\u{1343f}',
    // The format controls of shorthand.
    '\u{1bca0}'..='\u{1bca3}',
    // The format controls of musical notation.
    '\u{1d173}'..='\u{1d17a}',
    // The tag characters, which spell text nobody sees.
    '\u{e0000}'..='\u{e007f}',
];

/// The line and paragraph separators, which end a line without being a
/// line feed: an editor or a browser breaks the line there, and a terminal
/// shows nothing.
const LINE_SEPARATORS: RangeInclusive<char> = '\u{2028}'..='\u{2029}';

/// The characters that show as nothing and are no format characters of
/// Unicode, each listed with why it is here.
///
/// Each is a mark, a letter or a selector to Unicode, and a font draws it
/// as nothing. So one can make two names look the same, or carry text
/// after another character that nobody sees, as the tag characters do. The
/// list is written out for the reason [`FORMAT`] is.
const BLANK: [RangeInclusive<char>; 8] = [
    // The combining grapheme joiner, which joins nothing a reader sees.
    '\u{34f}'..='\u{34f}',
    // The Hangul choseong and jungseong fillers, which stand in for a
    // letter of a syllable and show as nothing alone.
    '\u{115f}'..='\u{1160}',
    // The Mongolian free variation selectors, which choose a letter's form
    // and show as nothing of their own.
    '\u{180b}'..='\u{180d}',
    '\u{180f}'..='\u{180f}',
    // The Hangul filler, a blank letter wide as a syllable.
    '\u{3164}'..='\u{3164}',
    // The variation selectors but the last, which choose the form of the
    // character before them. `U+FE0F`, which asks for an emoji's picture,
    // is left out: the emoji around it is what the reader sees.
    '\u{fe00}'..='\u{fe0e}',
    // The halfwidth Hangul filler.
    '\u{ffa0}'..='\u{ffa0}',
    // The variation selectors supplement: 240 more that show as nothing
    // and, one after another behind any character, can spell bytes nobody
    // sees.
    '\u{e0100}'..='\u{e01ef}',
];

/// The characters Unicode gives the property `Default_Ignorable_Code_Point`
/// (`DerivedCoreProperties.txt` of Unicode 16): a reader of text may pass
/// over each, and a font that has no glyph for one draws nothing in its
/// place.
///
/// The list is written out for the reason [`FORMAT`] is. Unicode holds
/// whole blocks of it for characters it has yet to assign, so a later
/// version moves none of these ends by giving one of them a character.
const DEFAULT_IGNORABLE: [RangeInclusive<char>; 17] = [
    // The soft hyphen.
    '\u{ad}'..='\u{ad}',
    // The combining grapheme joiner.
    '\u{34f}'..='\u{34f}',
    // The Arabic letter mark.
    '\u{61c}'..='\u{61c}',
    // The Hangul choseong and jungseong fillers.
    '\u{115f}'..='\u{1160}',
    // The Khmer inherent vowels, which are in the text and never drawn.
    '\u{17b4}'..='\u{17b5}',
    // The Mongolian free variation selectors and vowel separator.
    '\u{180b}'..='\u{180f}',
    // Zero-width spaces and joiners, and the two marks of direction.
    '\u{200b}'..='\u{200f}',
    // The embeddings and overrides of direction.
    '\u{202a}'..='\u{202e}',
    // The word joiner, the invisible operators and the isolates.
    '\u{2060}'..='\u{206f}',
    // The Hangul filler.
    '\u{3164}'..='\u{3164}',
    // The variation selectors, the one that asks for a picture among them.
    '\u{fe00}'..='\u{fe0f}',
    // The byte order mark.
    '\u{feff}'..='\u{feff}',
    // The halfwidth Hangul filler.
    '\u{ffa0}'..='\u{ffa0}',
    // Nine code points that no character has yet.
    '\u{fff0}'..='\u{fff8}',
    // The format controls of shorthand.
    '\u{1bca0}'..='\u{1bca3}',
    // The format controls of musical notation.
    '\u{1d173}'..='\u{1d17a}',
    // The tag characters, the variation selectors supplement, and the rest
    // of their plane's first block, which no character has yet.
    '\u{e0000}'..='\u{e0fff}',
];

/// Whether `character` is a format character of Unicode: one that shows as
/// nothing, such as a zero-width space, a bidirectional control or a tag,
/// or that shapes the characters after it, such as an Arabic number sign.
///
/// This is the one list every component reads, so that what one escapes
/// another does not let through. A log that drops what would make a line
/// read otherwise than it is drops these, and keeps the line separators,
/// which a runner reads as white space; [`is_invisible`] adds them.
///
/// ```
/// use lunarlight_shown::is_format;
///
/// assert!(is_format('\u{202e}') && is_format('\u{600}') && is_format('\u{e0041}'));
/// assert!(!is_format('\u{2028}') && !is_format('\u{1b}') && !is_format('é'));
/// ```
#[must_use]
pub fn is_format(character: char) -> bool {
    FORMAT.iter().any(|range| range.contains(&character))
}

/// Whether `character` changes what a reader sees without a mark of its
/// own: a format character ([`is_format`]), one of the two separators
/// that end a line without being a line feed (`U+2028` and `U+2029`), or
/// a blank that is no format character, such as a variation selector or a
/// Hangul filler.
///
/// These are what [`Shown`] writes as their escapes, besides the control
/// characters and the backslash.
///
/// ```
/// use lunarlight_shown::is_invisible;
///
/// assert!(is_invisible('\u{202e}') && is_invisible('\u{2028}') && is_invisible('\u{3164}'));
/// assert!(!is_invisible('\u{1b}') && !is_invisible('\u{a0}') && !is_invisible('\u{fe0f}'));
/// ```
#[must_use]
pub fn is_invisible(character: char) -> bool {
    is_format(character)
        || LINE_SEPARATORS.contains(&character)
        || BLANK.iter().any(|range| range.contains(&character))
}

/// Whether Unicode lets a reader pass over `character` as if it were not
/// there, by its property `Default_Ignorable_Code_Point`: for a caller that
/// refuses a name in which two readers could see two different texts.
///
/// It is no wider form of [`is_invisible`] and no narrower one, and nothing
/// here escapes a character by it. It holds every variation selector,
/// `U+FE0F` in an ordinary emoji among them, and the Khmer inherent vowels,
/// which an honest text may have. It leaves out what has a mark or ends a
/// line: the Arabic number signs and the line separators.
///
/// ```
/// use lunarlight_shown::{is_default_ignorable, is_invisible};
///
/// assert!(is_default_ignorable('\u{fe0f}') && !is_invisible('\u{fe0f}'));
/// assert!(!is_default_ignorable('\u{2028}') && is_invisible('\u{2028}'));
/// ```
#[must_use]
pub fn is_default_ignorable(character: char) -> bool {
    DEFAULT_IGNORABLE
        .iter()
        .any(|range| range.contains(&character))
}

/// One value, such as a name or a path, written so that nothing in it acts
/// on the terminal or hides from the reader.
///
/// ```
/// use lunarlight_shown::Shown;
///
/// let name = "invoice\u{202e}fdp.exe\n\u{1b}[2J";
/// assert_eq!(Shown(name).to_string(), r"invoice\u{202e}fdp.exe\n\u{1b}[2J");
/// assert_eq!(Shown(r"C:\work\n").to_string(), r"C:\\work\\n");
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
/// spaces and joiners, the tag characters, the line and paragraph
/// separators, the other format characters of Unicode, and the variation
/// selectors and fillers that a font draws as nothing ([`is_invisible`]).
/// `U+FE0F`, which asks for an emoji's picture, is the one selector left
/// as it is. An Arabic number sign has a mark, and is escaped
/// all the same, since it stretches beneath the digits after it and they
/// read as part of it. The cost is that a value
/// which uses one honestly, an emoji joined from several or a word in a
/// script that needs a joiner, shows its parts and the escape between them.
/// Text is shown this way to find out what it is, so that is the side to
/// err on.
///
/// # No text reads as an escape
///
/// A backslash is written as two, `\\`. Were it written as itself, a name
/// that spells `\n` with a backslash and an `n` would read the same as one
/// that holds a line feed, and a stranger could forge the look of a control
/// character or hide that a name has none. So two values that differ are
/// never written the same: every backslash that is written begins an
/// escape. A Windows path shows each of its backslashes doubled.
///
/// Every other character is written as itself: a combining mark, an accent
/// or an emoji is what the reader sees, and escaping it would hide the
/// value it belongs to. The escapes are those of Rust's
/// [`char::escape_default`], so the same text is written the same way in
/// every language that answers the shared vectors.
///
/// The escape is written as it is, without the padding or the precision a
/// format string asks for. A column of names is lined up by the
/// [`columns`](lunarlight_unicode::columns) of `Shown(name).to_string()`, and
/// held to a width by [`shown_within`].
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
/// (`U+0000` to `U+001F` and `U+007F` to `U+009F`), an invisible one
/// ([`is_invisible`]), or the backslash, which every escape begins with.
///
/// It follows this crate's own definition, what a person reading a
/// terminal or a log cannot see. The escapes of ci, markdown, xml, yaml,
/// TOML and codegen look alike and each follows the definition of its own
/// reader, so none is shared with another.
fn escaped(character: char) -> bool {
    character == '\\' || character.is_control() || is_invisible(character)
}

#[cfg(test)]
mod tables;

#[cfg(test)]
mod tests {
    use lunarlight_testkit::fits;

    use super::{Shown, ShownLines, escaped, is_default_ignorable, is_format, is_invisible, lines};

    #[test]
    fn a_value_is_written_as_itself_where_nothing_in_it_is_escaped() {
        for plain in [
            "",
            "src/app",
            "naïve café ✓ \u{a0}",
            "a \"b\" 'c' /d",
            "e\u{301}",
            "heart\u{2764}\u{fe0f}",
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
    fn a_backslash_is_written_as_two_so_that_no_text_reads_as_an_escape() {
        assert_eq!(Shown("a\nb").to_string(), r"a\nb");
        assert_eq!(Shown(r"a\nb").to_string(), r"a\\nb");
        assert_eq!(Shown(r"C:\work\").to_string(), r"C:\\work\\");
        assert_eq!(ShownLines("a\\\nb\\").to_string(), "a\\\\\nb\\\\");
    }

    #[test]
    fn a_blank_that_is_no_format_character_is_written_as_its_escape() {
        assert_eq!(
            Shown("hangul\u{3164}filler selector\u{fe00} more\u{e0100} cgj\u{34f}").to_string(),
            r"hangul\u{3164}filler selector\u{fe00} more\u{e0100} cgj\u{34f}"
        );
        assert_eq!(
            Shown("heart\u{2764}\u{fe0f}").to_string(),
            "heart\u{2764}\u{fe0f}"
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
        assert_eq!(
            ShownLines::lines_of("one\r\ntwo\n").collect::<Vec<_>>(),
            ["one", "two", ""]
        );
    }

    #[test]
    fn a_line_ends_at_a_line_feed_with_the_carriage_return_before_it() {
        assert_eq!(lines("").collect::<Vec<_>>(), [""]);
        assert_eq!(lines("a\r\nb\n").collect::<Vec<_>>(), ["a", "b", ""]);
        assert_eq!(lines("a\rb\r").collect::<Vec<_>>(), ["a\rb"]);
        assert_eq!(lines("\r\r\n").collect::<Vec<_>>(), ["\r", ""]);
    }

    /// Each range by its ends, as `DerivedCoreProperties.txt` has them, and
    /// the count that file gives.
    #[test]
    fn the_default_ignorable_characters_are_unicodes() {
        let ranges = [
            ('\u{ad}', '\u{ad}'),
            ('\u{34f}', '\u{34f}'),
            ('\u{61c}', '\u{61c}'),
            ('\u{115f}', '\u{1160}'),
            ('\u{17b4}', '\u{17b5}'),
            ('\u{180b}', '\u{180f}'),
            ('\u{200b}', '\u{200f}'),
            ('\u{202a}', '\u{202e}'),
            ('\u{2060}', '\u{206f}'),
            ('\u{3164}', '\u{3164}'),
            ('\u{fe00}', '\u{fe0f}'),
            ('\u{feff}', '\u{feff}'),
            ('\u{ffa0}', '\u{ffa0}'),
            ('\u{fff0}', '\u{fff8}'),
            ('\u{1bca0}', '\u{1bca3}'),
            ('\u{1d173}', '\u{1d17a}'),
            ('\u{e0000}', '\u{e0fff}'),
        ];
        let mut count = 0_u32;
        for character in '\u{0}'..=char::MAX {
            let listed = ranges
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&character));
            assert_eq!(is_default_ignorable(character), listed, "{character:?}");
            count += u32::from(listed);
        }
        assert_eq!(count, 4_174);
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
        let format = [
            ('\u{ad}', '\u{ad}'),
            ('\u{600}', '\u{605}'),
            ('\u{61c}', '\u{61c}'),
            ('\u{6dd}', '\u{6dd}'),
            ('\u{70f}', '\u{70f}'),
            ('\u{890}', '\u{891}'),
            ('\u{8e2}', '\u{8e2}'),
            ('\u{180e}', '\u{180e}'),
            ('\u{200b}', '\u{200f}'),
            ('\u{202a}', '\u{202e}'),
            ('\u{2060}', '\u{206f}'),
            ('\u{feff}', '\u{feff}'),
            ('\u{fff9}', '\u{fffb}'),
            ('\u{110bd}', '\u{110bd}'),
            ('\u{110cd}', '\u{110cd}'),
            ('\u{13430}', '\u{1343f}'),
            ('\u{1bca0}', '\u{1bca3}'),
            ('\u{1d173}', '\u{1d17a}'),
            ('\u{e0000}', '\u{e007f}'),
        ];
        let in_any = |ranges: &[(char, char)], character: char| {
            ranges
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&character))
        };
        let separators = [('\u{2028}', '\u{2029}')];
        let blank = [
            ('\u{34f}', '\u{34f}'),
            ('\u{115f}', '\u{1160}'),
            ('\u{180b}', '\u{180d}'),
            ('\u{180f}', '\u{180f}'),
            ('\u{3164}', '\u{3164}'),
            ('\u{fe00}', '\u{fe0e}'),
            ('\u{ffa0}', '\u{ffa0}'),
            ('\u{e0100}', '\u{e01ef}'),
        ];
        let controls = [('\u{0}', '\u{1f}'), ('\u{7f}', '\u{9f}')];
        let (mut formats, mut invisibles, mut escapes) = (0_u32, 0_u32, 0_u32);
        for character in '\u{0}'..=char::MAX {
            let listed = in_any(&format, character);
            let invisible = listed || in_any(&separators, character) || in_any(&blank, character);
            assert_eq!(is_format(character), listed, "{character:?}");
            assert_eq!(is_invisible(character), invisible, "{character:?}");
            assert_eq!(
                escaped(character),
                character == '\\' || invisible || in_any(&controls, character),
                "{character:?}"
            );
            formats += u32::from(is_format(character));
            invisibles += u32::from(is_invisible(character));
            escapes += u32::from(escaped(character));
        }
        let format_count =
            1 + 6 + 1 + 1 + 1 + 2 + 1 + 1 + 5 + 5 + 16 + 1 + 3 + 1 + 1 + 16 + 4 + 8 + 128;
        assert_eq!(formats, format_count);
        let blank_count = 1 + 2 + 3 + 1 + 1 + 15 + 1 + 240;
        assert_eq!(invisibles, format_count + 2 + blank_count);
        assert_eq!(escapes, format_count + 2 + blank_count + 32 + 33 + 1);
        let beside = [
            '\u{5ff}',
            '\u{606}',
            '\u{8e1}',
            '\u{8e3}',
            '\u{110be}',
            '\u{e0080}',
            '\u{34e}',
            '\u{350}',
            '\u{115e}',
            '\u{1161}',
            '\u{180a}',
            '\u{1810}',
            '\u{3163}',
            '\u{3165}',
            '\u{fdff}',
            '\u{ff9f}',
            '\u{ffa1}',
            '\u{e00ff}',
            '\u{e01f0}',
        ];
        for seen in [
            ' ', '~', '\u{a0}', 'é', '✓', '\u{fe0f}', '\u{202f}', '\u{2027}', '\u{205f}',
        ]
        .into_iter()
        .chain(beside)
        {
            assert!(!escaped(seen), "{seen:?}");
        }
    }
}
