//! Where two files first differ, said in a few lines.
//!
//! A failure that prints two whole files buries the one place that matters,
//! and a file of a megabyte is no message at all. So the first line that
//! differs is shown, cut down to the stretch around the first byte that does.

/// How much of a line is shown before the first byte that differs.
const BEFORE: usize = 32;

/// How much of a line is shown in all.
const SHOWN: usize = 80;

/// Where `written` first differs from `expected`: the line and the column, both
/// counted from 1, and that line of each. `None` when they are the same.
///
/// A line ends with its `\n`, and every line is shown escaped, so a missing last
/// newline or a `\r` that is there in one and not in the other can be seen. A
/// column counts bytes.
pub(crate) fn first_difference(expected: &[u8], written: &[u8]) -> Option<String> {
    if expected == written {
        return None;
    }
    let mut ours = expected.split_inclusive(|byte| *byte == b'\n');
    let mut theirs = written.split_inclusive(|byte| *byte == b'\n');
    let mut line = 1_usize;
    loop {
        match (ours.next(), theirs.next()) {
            (Some(one), Some(other)) if one == other => line = line.saturating_add(1),
            (one, other) => {
                let column = common(one.unwrap_or_default(), other.unwrap_or_default());
                return Some(format!(
                    "line {line}, column {}:\n  expected {}\n  written  {}",
                    column.saturating_add(1),
                    shown(one, column),
                    shown(other, column),
                ));
            }
        }
    }
}

/// How many bytes `one` and `other` start with in common.
fn common(one: &[u8], other: &[u8]) -> usize {
    one.iter()
        .zip(other)
        .take_while(|(mine, theirs)| mine == theirs)
        .count()
}

/// `line`, escaped, cut down to the stretch around `column`.
fn shown(line: Option<&[u8]>, column: usize) -> String {
    let Some(line) = line else {
        return "nothing: the file has ended".to_owned();
    };
    let start = column.saturating_sub(BEFORE);
    let end = start.saturating_add(SHOWN).min(line.len());
    let part = line.get(start..end).unwrap_or_default();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < line.len() { "…" } else { "" };
    format!("{before}{:?}{after}", String::from_utf8_lossy(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_bytes_have_no_difference() {
        assert_eq!(first_difference(b"", b""), None);
        assert_eq!(first_difference(b"a\nb\n", b"a\nb\n"), None);
    }

    #[test]
    fn the_first_line_that_differs_is_shown_and_no_other() {
        assert_eq!(
            first_difference(b"one\ntwo\nthree\nfour\n", b"one\ntwo\nthere\nfive\n").unwrap(),
            "line 3, column 3:\n  expected \"three\\n\"\n  written  \"there\\n\""
        );
    }

    #[test]
    fn what_cannot_be_seen_is_escaped() {
        assert_eq!(
            first_difference(b"one\r\ntwo\r\n", b"one\ntwo\n").unwrap(),
            "line 1, column 4:\n  expected \"one\\r\\n\"\n  written  \"one\\n\"",
            "a carriage return"
        );
        assert_eq!(
            first_difference(b"end\n", b"end").unwrap(),
            "line 1, column 4:\n  expected \"end\\n\"\n  written  \"end\"",
            "a last newline"
        );
        assert_eq!(
            first_difference(b"\xff\t", b"\xff ").unwrap(),
            "line 1, column 2:\n  expected \"\u{fffd}\\t\"\n  written  \"\u{fffd} \"",
            "bytes that are no text"
        );
    }

    #[test]
    fn a_file_that_ends_early_says_so() {
        assert_eq!(
            first_difference(b"a\nb\n", b"a\n").unwrap(),
            "line 2, column 1:\n  expected \"b\\n\"\n  written  nothing: the file has ended"
        );
        assert_eq!(
            first_difference(b"", b"x").unwrap(),
            "line 1, column 1:\n  expected nothing: the file has ended\n  written  \"x\""
        );
    }

    #[test]
    fn a_long_line_is_shown_around_where_it_differs() {
        let expected = format!("{}X{}\n", "a".repeat(100), "b".repeat(100));
        let written = format!("{}Y{}\n", "a".repeat(100), "b".repeat(100));
        let shown = |middle: char| {
            format!(
                "…\"{}{middle}{}\"…",
                "a".repeat(BEFORE),
                "b".repeat(SHOWN - BEFORE - 1)
            )
        };
        assert_eq!(
            first_difference(expected.as_bytes(), written.as_bytes()).unwrap(),
            format!(
                "line 1, column 101:\n  expected {}\n  written  {}",
                shown('X'),
                shown('Y')
            )
        );
    }

    #[test]
    fn a_line_is_cut_only_where_it_goes_on() {
        let start = format!("{}X\n", "a".repeat(BEFORE));
        let other = format!("{}Y\n", "a".repeat(BEFORE));
        assert_eq!(
            first_difference(start.as_bytes(), other.as_bytes()).unwrap(),
            format!(
                "line 1, column {}:\n  expected {:?}\n  written  {:?}",
                BEFORE + 1,
                start,
                other
            ),
            "nothing is cut at either end"
        );
        let later = format!("{}X\n", "a".repeat(BEFORE + 1));
        let other = format!("{}Y\n", "a".repeat(BEFORE + 1));
        assert_eq!(
            first_difference(later.as_bytes(), other.as_bytes()).unwrap(),
            format!(
                "line 1, column {}:\n  expected …{:?}\n  written  …{:?}",
                BEFORE + 2,
                later.get(1..).unwrap(),
                other.get(1..).unwrap()
            ),
            "one byte is cut before"
        );
        let exact = format!("{}X", "a".repeat(SHOWN - 1));
        let other = format!("{}Y", "a".repeat(SHOWN - 1));
        let shown = first_difference(exact.as_bytes(), other.as_bytes()).unwrap();
        assert!(
            !shown.contains("\"…"),
            "a line that fits is not cut after: {shown}"
        );
    }
}
