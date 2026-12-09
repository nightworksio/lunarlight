//! Where the parser's places are in bytes.
//!
//! The parser counts a place in characters, with one exception: the rest of
//! the line of a reserved directive, any but `%YAML` and `%TAG`, it counts
//! in bytes. A character beyond ASCII there moves every place after it by
//! the bytes it takes past one. A place is a byte here, so each of the
//! parser's counts is mapped to the byte it stands for, that line's
//! characters taking as many of its counts as they take bytes.
//!
//! The parser reads a line as a directive where a `%` starts it in a
//! document's prologue: at the start of the text or after a `...` that ends
//! a document, before the `---` or the first line of content that starts
//! the next. A `%` that starts a line anywhere else is no directive, as a
//! text that reads holds none there. A byte order mark that starts a line
//! is no part of it to the parser, which counts it as one, whatever line
//! it stands on, and reads a `%` after it as the line's first character.

/// Where each of the parser's counts is in bytes.
pub(crate) struct Offsets {
    /// The byte each count starts at, for a text that is not ASCII alone:
    /// in one that is, a count is a byte.
    starts: Option<Vec<usize>>,
    /// The length of the text, which is where a count past its end is.
    end: usize,
}

impl Offsets {
    pub(crate) fn new(text: &str) -> Self {
        let starts = (!text.is_ascii()).then(|| counts(text));
        Self {
            starts,
            end: text.len(),
        }
    }

    /// The byte the parser's count `index` stands for.
    pub(crate) fn byte(&self, index: usize) -> usize {
        match &self.starts {
            Some(starts) => starts.get(index).copied().unwrap_or(self.end),
            None => index.min(self.end),
        }
    }
}

/// The byte each of the parser's counts of `text` stands for.
fn counts(text: &str) -> Vec<usize> {
    let mut starts = Vec::with_capacity(text.len());
    let mut prologue = true;
    let mut at = 0_usize;
    for line in text.split_inclusive(['\n', '\r']) {
        let body = line.trim_end_matches(['\n', '\r']);
        let seen = body.trim_start_matches('\u{feff}');
        let marks = body.len().saturating_sub(seen.len());
        let directive = prologue && seen.starts_with('%');
        let name = seen.get(1..).unwrap_or_default().split([' ', '\t']).next();
        let in_bytes = directive && !matches!(name, Some("YAML" | "TAG"));
        // A `...` ends a document, or none where it stands in a prologue,
        // and what follows it is a prologue either way.
        if marker(seen, "...") {
            prologue = true;
        } else if prologue && !directive && !blank(seen) {
            prologue = false;
        }
        for (offset, character) in line.char_indices() {
            let start = at.saturating_add(offset);
            let taken = if in_bytes && offset >= marks {
                character.len_utf8()
            } else {
                1
            };
            starts.extend(std::iter::repeat_n(start, taken));
        }
        at = at.saturating_add(line.len());
    }
    starts
}

/// Whether `line` is blank or a comment, which a prologue may hold.
fn blank(line: &str) -> bool {
    let line = line.trim_start_matches([' ', '\t']);
    line.is_empty() || line.starts_with('#')
}

/// Whether `line` starts with the document marker `marker` standing alone.
fn marker(line: &str, marker: &str) -> bool {
    line.strip_prefix(marker)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_index_is_its_byte_and_one_past_the_end_is_the_end() {
        let ascii = Offsets::new("abc");
        assert!(ascii.starts.is_none(), "a character is a byte");
        assert_eq!(
            (ascii.byte(0), ascii.byte(2), ascii.byte(3), ascii.byte(9)),
            (0, 2, 3, 3)
        );
        let wide = Offsets::new("aé€b");
        assert_eq!(wide.starts.as_deref(), Some(&[0, 1, 3, 6][..]));
        assert_eq!(
            (wide.byte(0), wide.byte(1), wide.byte(2), wide.byte(3)),
            (0, 1, 3, 6)
        );
        assert_eq!((wide.byte(4), wide.byte(99)), (7, 7));
    }

    #[test]
    fn a_reserved_directive_s_line_is_counted_in_bytes() {
        // `%FOO 😀 b` takes four counts for its emoji, as the parser counts.
        let text = "%FOO \u{1F600} b\n--- a\n";
        let offsets = Offsets::new(text);
        assert_eq!(offsets.byte(16), 16, "the `a`");
        assert_eq!(text.get(16..17), Some("a"));
        // A byte order mark before it is one count, as on any line.
        let text = "\u{feff}%FOO \u{e9}\n--- a\n";
        assert_eq!(Offsets::new(text).byte(13), 15, "the `a`");
        assert_eq!(text.get(15..16), Some("a"));
        // And a `%` after one in a later prologue starts a directive.
        let text = "a\n...\n\u{feff}%FOO \u{e9}\n--- b\n";
        assert_eq!(Offsets::new(text).byte(19), 21, "the `b`");
        assert_eq!(text.get(21..22), Some("b"));
        // A `...` that starts the text leaves it in its prologue.
        let text = "...\n\u{feff}%FOO \u{e9}\n---\nk: v\n";
        assert_eq!(Offsets::new(text).byte(17), 19, "the `k`");
        assert_eq!(text.get(19..20), Some("k"));
    }

    #[test]
    fn only_a_prologue_s_directive_is_counted_in_bytes() {
        // A version directive, and a `%` in a document's content, count in
        // characters.
        let text = "%YAML 1.2 # \u{e9}\n--- a\n";
        assert_eq!(Offsets::new(text).byte(19), 20);
        let text = "a\n%FOO \u{e9}\n";
        assert_eq!(Offsets::new(text).byte(8), 9);
        // After `...` a prologue starts again, and a comment keeps it open.
        let text = "a\n...\n# c\n%FOO \u{e9}\n--- b\n";
        assert_eq!(Offsets::new(text).byte(23), 23);
        let text = "---\n...x\n";
        assert_eq!(Offsets::new(text).byte(5), 5);
    }

    #[test]
    fn a_document_marker_stands_alone() {
        assert!(marker("...", "..."));
        assert!(marker("... # c", "..."));
        assert!(!marker("....", "..."));
        assert!(blank("  # c") && blank("") && !blank("a"));
    }
}
