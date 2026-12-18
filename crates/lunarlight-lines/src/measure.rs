//! How long a text is, as a limit counts it, and a text shortened to one.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

/// What a limit on a text's length counts.
///
/// One text has four lengths once it holds more than ASCII, and every
/// limit counts one of them: a store's field its bytes, JavaScript and a
/// service written in it its UTF-16 code units, Rust and a database its
/// code points, and a reader, and a service that counts as one, the
/// characters it sees. A text held to the wrong one passes a check here
/// and is refused there, or is cut shorter than it had to be.
///
/// It is not a [`Unit`](crate::Unit) of a column: a column is counted a
/// byte at a time, and a grapheme is known only from the characters
/// around it.
///
/// ```
/// use lunarlight_lines::Measure;
///
/// let text = "e\u{301} 👩‍💻";
/// assert_eq!(Measure::Bytes.count(text), 15);
/// assert_eq!(Measure::Utf16.count(text), 8);
/// assert_eq!(Measure::Chars.count(text), 6);
/// assert_eq!(Measure::Graphemes.count(text), 3);
/// assert_eq!(
///     Measure::Chars.shortened("A long title", 7, "\u{2026}").as_deref(),
///     Some("A long\u{2026}")
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Measure {
    /// In code points, Unicode scalar values, as Rust's `chars` counts
    /// them.
    Chars,
    /// In bytes of UTF-8.
    Bytes,
    /// In UTF-16 code units, as JavaScript's `length` counts them: a
    /// character beyond `U+FFFF` is two.
    Utf16,
    /// In extended grapheme clusters, Unicode's characters as a reader
    /// sees them: a letter and the accents on it, or a family of people
    /// joined into one picture, are one.
    Graphemes,
}

impl Measure {
    /// Every measure, in the order a vector names them.
    pub const ALL: [Self; 4] = [Self::Bytes, Self::Utf16, Self::Chars, Self::Graphemes];

    /// The length of `text` as this counts it.
    #[must_use]
    pub fn count(self, text: &str) -> usize {
        match self {
            Self::Chars => text.chars().count(),
            Self::Bytes => text.len(),
            Self::Utf16 => text.encode_utf16().count(),
            Self::Graphemes => text.graphemes(true).count(),
        }
    }

    /// Whether `text` is at most `most` long, as this counts it.
    ///
    /// Counting stops as soon as `text` is past `most`, so a long text
    /// held to a short limit is not counted through to its end.
    #[must_use]
    pub fn fits(self, text: &str, most: usize) -> bool {
        match self {
            Self::Chars => text.chars().nth(most).is_none(),
            Self::Bytes => text.len() <= most,
            Self::Utf16 => text.encode_utf16().nth(most).is_none(),
            Self::Graphemes => text.graphemes(true).nth(most).is_none(),
        }
    }

    /// `text` within `most` as this counts it: as it is where it fits, and
    /// otherwise cut between graphemes with `ellipsis` after what is kept,
    /// to say that more was cut off, the ellipsis counted in `most`.
    ///
    /// A cut between graphemes never takes an accent from its letter or a
    /// person from a family joined into one picture. White space before
    /// the cut is left out, so a text cut after a word ends at the word.
    /// Nothing where the ellipsis alone is longer than `most`, or where no
    /// grapheme but white space fits beside it: what is shown in its place
    /// is the caller's to choose.
    #[must_use]
    pub fn shortened<'t>(self, text: &'t str, most: usize, ellipsis: &str) -> Option<Cow<'t, str>> {
        if self.fits(text, most) {
            return Some(Cow::Borrowed(text));
        }
        let room = most.checked_sub(self.count(ellipsis))?;
        let kept = graphemes_within(text, room, |grapheme| self.count(grapheme)).trim_end();
        (!kept.is_empty()).then(|| Cow::Owned(format!("{kept}{ellipsis}")))
    }

    /// The measure's name, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chars => "chars",
            Self::Bytes => "bytes",
            Self::Utf16 => "utf16",
            Self::Graphemes => "graphemes",
        }
    }
}

/// The longest start of `text` made of whole graphemes whose lengths, as
/// `count` tells each, add up to at most `room`: where a text is cut to fit
/// a limit, so that no accent is taken from its letter and no family of
/// people is broken into its members.
///
/// `count` is how the limit counts a piece of text: a [`Measure`], as
/// [`Measure::shortened`] counts, or the caller's own, such as the bytes a
/// piece takes once it is escaped into JSON. A cut that ends in an
/// ellipsis leaves the ellipsis's room out of `room`.
///
/// ```
/// use lunarlight_lines::graphemes_within;
///
/// let family = "\u{1F469}\u{200D}\u{1F467}";
/// let text = format!("ab{family}");
/// assert_eq!(graphemes_within(&text, 4, str::len), "ab");
/// assert_eq!(graphemes_within(&text, 13, str::len), text);
/// ```
pub fn graphemes_within(text: &str, room: usize, count: impl Fn(&str) -> usize) -> &str {
    let mut kept = 0_usize;
    let mut end = 0_usize;
    for (at, grapheme) in text.grapheme_indices(true) {
        kept = kept.saturating_add(count(grapheme));
        if kept > room {
            break;
        }
        end = at.saturating_add(grapheme.len());
    }
    text.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_measure_counts_its_own_unit() {
        // An accented letter of two code points, a space, and a woman at a
        // computer: three code points joined, two of them beyond U+FFFF.
        let text = "e\u{301} \u{1f469}\u{200d}\u{1f4bb}";
        assert_eq!(Measure::Bytes.count(text), 15);
        assert_eq!(Measure::Utf16.count(text), 8);
        assert_eq!(Measure::Chars.count(text), 6);
        assert_eq!(Measure::Graphemes.count(text), 3);
        for measure in Measure::ALL {
            assert_eq!(measure.count(""), 0, "{}", measure.name());
            assert_eq!(measure.count("abc"), 3, "{}", measure.name());
        }
    }

    #[test]
    fn a_text_fits_up_to_and_at_its_limit_and_not_past_it() {
        let text = "e\u{301} \u{1f469}\u{200d}\u{1f4bb}";
        for measure in Measure::ALL {
            let (length, name) = (measure.count(text), measure.name());
            assert!(measure.fits(text, length), "{name}");
            assert!(measure.fits(text, length.saturating_add(1)), "{name}");
            assert!(!measure.fits(text, length.saturating_sub(1)), "{name}");
            assert!(measure.fits("", 0), "{name}");
            assert!(!measure.fits("a", 0), "{name}");
        }
    }

    #[test]
    fn a_text_is_shortened_between_graphemes_with_an_ellipsis() {
        const ELLIPSIS: &str = "\u{2026}";
        let short = |text, most, measure: Measure| measure.shortened(text, most, ELLIPSIS);
        assert_eq!(
            short("short", 5, Measure::Chars),
            Some(Cow::Borrowed("short"))
        );
        assert_eq!(
            short("a long title", 7, Measure::Chars).as_deref(),
            Some("a long\u{2026}")
        );
        assert_eq!(
            short("\u{e9}\u{e9}\u{e9}\u{e9}", 5, Measure::Bytes).as_deref(),
            Some("\u{e9}\u{2026}")
        );
        assert_eq!(
            short("e\u{301}e\u{301}e\u{301}", 2, Measure::Graphemes).as_deref(),
            Some("e\u{301}\u{2026}")
        );
        assert_eq!(
            short(
                "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} family",
                4,
                Measure::Chars
            ),
            None
        );
        assert_eq!(short("long", 0, Measure::Chars), None);
        assert_eq!(short("long", 2, Measure::Bytes), None);
        assert_eq!(
            short("a  b", 3, Measure::Chars).as_deref(),
            Some("a\u{2026}")
        );
        assert_eq!(short("   abc", 2, Measure::Chars), None);
        assert_eq!(short("", 0, Measure::Chars), Some(Cow::Borrowed("")));
        // The graphemes kept are counted up to and at the room beside the
        // ellipsis, and not past it.
        assert_eq!(
            short("abcdef", 4, Measure::Chars).as_deref(),
            Some("abc\u{2026}")
        );
        assert_eq!(
            Measure::Utf16.shortened("abcdef", 5, "...").as_deref(),
            Some("ab...")
        );
        assert_eq!(
            Measure::Chars.shortened("abcdef", 3, "").as_deref(),
            Some("abc")
        );
    }

    #[test]
    fn a_text_is_cut_between_graphemes_by_the_caller_s_count() {
        // A quote counts two, as JSON escapes it.
        let escaped = |piece: &str| piece.len().saturating_add(piece.matches('"').count());
        assert_eq!(graphemes_within("a\"cd", 2, escaped), "a");
        assert_eq!(graphemes_within("a\"cd", 3, escaped), "a\"");
        assert_eq!(graphemes_within("abc", 0, escaped), "");
        assert_eq!(graphemes_within("abc", 9, escaped), "abc");
        assert_eq!(graphemes_within("e\u{301}x", 2, str::len), "");
        assert_eq!(graphemes_within("e\u{301}x", 3, str::len), "e\u{301}");
        assert_eq!(graphemes_within("", 0, str::len), "");
    }

    #[test]
    fn each_measure_has_one_name() {
        let names = Measure::ALL.map(Measure::name);
        assert_eq!(names, ["bytes", "utf16", "chars", "graphemes"]);
    }
}
