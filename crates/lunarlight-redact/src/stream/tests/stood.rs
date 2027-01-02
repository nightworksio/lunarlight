//! The words that the marker stands in for, in the lines of a body past what a
//! stream holds.

use super::*;
use crate::rules::body::MOST_HELD_BYTES;

/// Where a known value goes on into a line of a body, the rest of that line is let
/// go of from past it, and each marker in it is told from the words beside it by
/// where it stands in what is written.
#[test]
fn a_word_let_go_of_after_the_rest_of_a_known_value_is_the_marker() {
    let redactor = Redactor::builder()
        .known(known(&["two\nab", "hunter2"]))
        .build()
        .unwrap();
    let line = format!("{}\n", "QUJD".repeat(500));
    let text = format!("two\nab hunter2 {line}") + &line.repeat(39);
    let pieces = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    let (out, report) = streamed(redactor.stream(), pieces);
    let early = "[REDACTED]\n".repeat(6);
    assert_eq!(
        out,
        format!(
            "[REDACTED] [REDACTED] [REDACTED]\n{early}{}",
            line.repeat(33)
        )
    );
    assert_eq!(report.count("known"), 2);
    assert_eq!(report.count("overlong"), 7);
}

/// A line that ends a key may have what looks like the body of the next one after the
/// end, and is held with it. It ends the key all the same once the lines above it are
/// let go of.
#[test]
fn an_end_that_is_held_with_a_body_after_it_still_ends_its_key() {
    let redactor = Redactor::builder().build().unwrap();
    let line = format!("{}\n", "QUJD".repeat(MOST_HELD_BYTES / 12));
    let end = joined("-----END PRIV<>ATE KEY-----") + &line;
    let text = format!("{end}{line}{end}{line}");
    let (out, report) = streamed(redactor.stream(), text.as_bytes().chunks(1_000));
    let body = line.trim_end();
    assert_eq!(
        out,
        joined("-----END PRIV<>ATE KEY-----") + &format!("[REDACTED]\n[REDACTED]{body}\n{body}\n")
    );
    assert_eq!(report.count("shape:private_key"), 1);
}
