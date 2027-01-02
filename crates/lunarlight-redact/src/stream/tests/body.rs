//! The body of a key that begins within a line, whose end is still to come.

use super::*;

/// A key's body may begin right after a marker, or after a known value that
/// is one when the text is read again, and its end on a line after it.
#[test]
fn a_body_right_after_a_marker_is_held_until_its_end_may_have_come() {
    let redactor = Redactor::builder()
        .known(known(&["x-", "cd", "\n~"]))
        .build()
        .unwrap();
    let body = "QUJD".repeat(16);
    let end = joined("-----END PRIV<>ATE KEY-----");
    let after = "\nq".repeat(60);
    for (text, expected) in [
        (
            format!("ok\n[REDACTED]{body}\n{end}"),
            "ok\n[REDACTED][REDACTED]",
        ),
        (format!("ok\nx-{body}\n{end}"), "ok\n[REDACTED][REDACTED]"),
        (
            format!("ok\nx-x-cd{body} \n{end}"),
            "ok\n[REDACTED][REDACTED][REDACTED][REDACTED]",
        ),
        (format!("ok\n~{body}\n{end}"), "ok[REDACTED][REDACTED]"),
        // The end of one key, and a body of the next right after it.
        (
            format!("{body}\nb\n{end}[REDACTED]{body}\n{end}"),
            "[REDACTED][REDACTED][REDACTED]",
        ),
        (
            format!("ok\nx-{body}\nno end"),
            "ok\n[REDACTED]BODY\nno end",
        ),
    ] {
        let expected = expected.replace("BODY", &body);
        assert_eq!(
            cut_anywhere(&redactor, &format!("{text}{after}")),
            format!("{expected}{after}"),
            "{text:?}"
        );
    }
}

/// A key's body may begin right after what a key or a shape took, as after
/// a marker: that is one once the text is read again.
#[test]
fn a_body_right_after_what_a_rule_took_is_held_until_its_end_may_have_come() {
    let redactor = Redactor::builder().build().unwrap();
    let body = "QUJD".repeat(16);
    let end = joined("-----END PRIV<>ATE KEY-----");
    let begin = joined("-----BEGIN PRIV<>ATE KEY-----");
    let after = "\nq".repeat(60);
    let quoted = r#"password="hunter2""#;
    for (text, expected) in [
        (
            format!("{body}\n{end}{body}\n{end}"),
            "[REDACTED][REDACTED]",
        ),
        (
            format!("{begin}\n{body}\n{end}{body}\n{end}"),
            "[REDACTED][REDACTED]",
        ),
        (
            format!("{begin}QUJD{end}{body}\nQUI=\n{end}"),
            "[REDACTED][REDACTED]",
        ),
        // What is glued to a value goes with it, and leaves nothing for a body to
        // begin with.
        (
            format!("{quoted}{body}\n{end}"),
            "password=\"[REDACTED]\"[REDACTED]\nEND",
        ),
        (
            format!("{quoted}{body}\nno end"),
            "password=\"[REDACTED]\"[REDACTED]\nno end",
        ),
        // A key that a marker ends, beside a word that would be a header of it.
        (
            format!("{begin}\n[REDACTED]Authorization: Bearer Version: 1{body}\n{end}"),
            "[REDACTED][REDACTED]Authorization: [REDACTED] [REDACTED]",
        ),
        // And what is glued to a list.
        (
            format!("\"password\":[\"a\"]{}\n{end}", &body[..39]),
            "\"password\":[REDACTED]\nEND",
        ),
    ] {
        let expected = expected.replace("END", &end);
        assert_eq!(
            cut_anywhere(&redactor, &format!("{text}{after}")),
            format!("{expected}{after}"),
            "{text:?}"
        );
    }
}

/// Two ends with a body after each on its line, and more lines than are held:
/// what an end that is held runs back over is let go of before it, and goes
/// with it all the same.
#[test]
fn the_lines_an_end_runs_back_over_go_with_it_though_they_are_let_go_of_before_it() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let (most, some, fewer) = (
        full.repeat(MOST_RUN),
        full.repeat(60),
        full.repeat(MOST_RUN - 1),
    );
    let end = joined("-----END PRIV<>ATE KEY-----");
    let several = |before: &str, after: &str| {
        format!("ok\n[REDACTED]{most}{before}{end}{after}{some}{end}{after}{fewer}")
    };
    let closed = several("", "[REDACTED]") + &end;
    let expected = format!("ok\n{}", "[REDACTED]".repeat(6));
    assert_eq!(redactor.text(&closed), expected);
    let worded = format!("a b c {full}").repeat(MOST_RUN);
    for text in [
        several("", "[REDACTED]"),
        several("", " next "),
        // An end after a marker runs back over nothing before it.
        several("[REDACTED]", " next "),
        // An end that as many words stand before runs back past another.
        format!("ok\n{worded}{end} {full}x y z "),
    ] {
        for text in [format!("{text}{end}"), format!("{text}no.")] {
            for size in [1, 65, 4096] {
                let pieces = text.as_bytes().chunks(size);
                let (shown, _) = streamed(redactor.stream(), pieces);
                assert_eq!(shown, redactor.text(&text), "{size}");
            }
        }
    }
}

/// A line too long to be read ends no key, whether it is let go of or only
/// the lines before it are.
#[test]
fn an_end_is_read_with_the_lines_before_it_only_where_its_line_is_read() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let (most, some) = (full.repeat(MOST_RUN), full.repeat(60));
    let end = joined("-----END PRIV<>ATE KEY-----");
    let long = format!("{end}{} {full}", " .".repeat(20));
    let text = format!("ok\n{most}{long}{some}{end} {most}no.");
    let expected = format!("ok\n{most}[REDACTED]\n[REDACTED] {most}no.");
    for size in [1, 65, 4096] {
        let stream = redactor.stream().longest_line(100);
        let (shown, _) = streamed(stream, text.as_bytes().chunks(size));
        assert_eq!(shown, expected, "{size}");
    }
}
