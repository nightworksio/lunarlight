//! How long a text is, as a limit counts it.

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
            let length = measure.count(text);
            assert!(measure.fits(text, length), "{}", measure.name());
            assert!(
                measure.fits(text, length.saturating_add(1)),
                "{}",
                measure.name()
            );
            assert!(
                !measure.fits(text, length.saturating_sub(1)),
                "{}",
                measure.name()
            );
            assert!(measure.fits("", 0), "{}", measure.name());
            assert!(!measure.fits("a", 0), "{}", measure.name());
        }
    }

    #[test]
    fn each_measure_has_one_name() {
        let names = Measure::ALL.map(Measure::name);
        assert_eq!(names, ["bytes", "utf16", "chars", "graphemes"]);
    }
}
