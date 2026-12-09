//! What stands where scrubbing took something out.

use lunarlight_secret::{REDACTED, SecretText, Segment};

/// A text with markers in it, taken apart.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Marked<'t> {
    /// What is around the markers: one more than there are markers.
    pub(crate) around: Vec<&'t str>,
    /// The markers.
    markers: Vec<&'t str>,
}

impl<'t> Marked<'t> {
    pub(crate) fn new(text: &'t str) -> Self {
        let opened = REDACTED.trim_end_matches(']');
        let mut parts = Self {
            around: Vec::new(),
            markers: Vec::new(),
        };
        // `text` up to `from` is taken apart, and up to `rest` it was looked at.
        let (mut from, mut rest) = (text, text);
        while let Some((_, after)) = rest.split_once(opened) {
            rest = after;
            let Some(end) = after.strip_prefix(']').or_else(|| named(after)) else {
                continue;
            };
            let (before, marker) = from.split_at(
                from.len()
                    .saturating_sub(after.len())
                    .saturating_sub(opened.len()),
            );
            let (marker, _) = marker.split_at(marker.len().saturating_sub(end.len()));
            parts.around.push(before);
            parts.markers.push(marker);
            (from, rest) = (end, end);
        }
        parts.around.push(from);
        parts
    }

    /// The markers that name a secret, as they are written.
    pub(crate) fn named(&self) -> impl Iterator<Item = &'t str> {
        let markers = self.markers.iter().copied();
        markers.filter(|marker| *marker != REDACTED)
    }
}

/// The longest name a marker has, in characters. A text full of markers that do
/// not end is not read to its end for each of them.
pub(crate) const MOST_MARKER_CHARS: usize = 128;

/// `text` with what `change` makes of each piece around its markers.
pub(crate) fn outside(text: &str, mut change: impl FnMut(&str) -> String) -> String {
    let marked = Marked::new(text);
    let after = marked.markers.into_iter().chain([""]);
    let pieces = marked.around.into_iter().zip(after);
    pieces
        .flat_map(|(piece, marker)| [change(piece), marker.to_owned()])
        .collect()
}

/// What is after the name of a marker and its end, in what follows the opening.
fn named(after: &str) -> Option<&str> {
    let after = after.strip_prefix(':')?;
    let (end, _) = after
        .char_indices()
        .take(MOST_MARKER_CHARS + 1)
        .take_while(|(_, character)| !character.is_whitespace())
        .find(|(_, character)| *character == ']')?;
    let (name, rest) = after.split_at(end);
    rest.strip_prefix(']').filter(|_| !name.is_empty())
}

/// Whether `text` is a marker and nothing else.
pub(crate) fn alone(text: &str) -> bool {
    Marked::new(text).around == ["", ""]
}

/// Whether `asked` is what `recorded` says, where a marker says nothing: it
/// stands for any text, so a replay needs none of the secrets.
pub(crate) fn covers(recorded: &str, asked: &str) -> bool {
    let mut between = Marked::new(recorded).around.into_iter();
    let first = between.next().unwrap_or_default();
    let Some(last) = between.next_back() else {
        return first == asked;
    };
    let Some(mut rest) = asked
        .strip_prefix(first)
        .and_then(|rest| rest.strip_suffix(last))
    else {
        return false;
    };
    between.all(|text| {
        let found = rest.split_once(text);
        rest = found.map_or("", |(_, after)| after);
        found.is_some()
    })
}

/// `text` with a marker for each of its secrets, by name where `naming` asks
/// for that.
pub(crate) fn marked(text: &SecretText, naming: bool) -> String {
    text.segments()
        .iter()
        .map(|segment| match segment {
            Segment::Plain(text) => text.clone(),
            Segment::Secret(secret) if naming => secret.to_string(),
            Segment::Secret(_) => REDACTED.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn a_text_is_taken_apart_at_its_markers() {
        let marked = Marked::new("a[REDACTED]b[REDACTED:KEY]");
        assert_eq!(marked.around, ["a", "b", ""]);
        assert_eq!(marked.named().collect::<Vec<_>>(), ["[REDACTED:KEY]"]);
        assert_eq!(
            outside("a[REDACTED]b[REDACTED:KEY]", str::to_uppercase),
            "A[REDACTED]B[REDACTED:KEY]"
        );
        for text in [
            "",
            "[REDACTED",
            "[REDACTED:]",
            "[REDACTED:a b]",
            "[REDACTED:a",
        ] {
            assert_eq!(Marked::new(text).around, [text], "{text}");
        }
        for (length, names) in [(MOST_MARKER_CHARS, 1), (MOST_MARKER_CHARS + 1, 0)] {
            let text = format!("[REDACTED:{}]", "a".repeat(length));
            assert_eq!(Marked::new(&text).named().count(), names);
        }
        assert_eq!(
            Marked::new("x[REDACTED[REDACTED]y").around,
            ["x[REDACTED", "y"]
        );
        assert!(alone("[REDACTED:KEY]"));
        assert!(!alone("Bearer [REDACTED]"));
        assert!(!alone(""));
    }

    #[test]
    fn a_marker_covers_any_text() {
        for (recorded, asked, covered) in [
            ("abc", "abc", true),
            ("abc", "abcd", false),
            ("a[REDACTED]", "a", true),
            ("a[REDACTED]", "abc", true),
            ("a[REDACTED]", "bc", false),
            ("[REDACTED]c", "abc", true),
            ("[REDACTED]c", "ab", false),
            ("a[REDACTED]a", "a", false),
            ("/[REDACTED]/b/[REDACTED]/d", "/1/b/2/d", true),
            ("/[REDACTED]/b/[REDACTED]/d", "/1/c/2/d", false),
            ("[REDACTED]b[REDACTED]b[REDACTED]", "abc", false),
            ("[REDACTED][REDACTED]", "abc", true),
        ] {
            assert_eq!(covers(recorded, asked), covered, "{recorded} {asked}");
        }
    }

    #[test]
    fn a_secret_is_named_where_that_was_asked_for() {
        let text = SecretText::plain("Bearer ")
            .then_secret(Secret::named("KEY", "a"))
            .then_secret(Secret::new("b"));
        assert_eq!(marked(&text, true), "Bearer [REDACTED:KEY][REDACTED]");
        assert_eq!(marked(&text, false), "Bearer [REDACTED][REDACTED]");
    }
}
