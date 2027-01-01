//! A value that goes on past its line, over what a known value took.

use super::*;

/// What a known value takes of a line's end, a value that goes on past its
/// line goes on over, whole, twice and in pieces alike.
#[test]
fn a_value_that_goes_on_is_read_as_it_is_written_without_what_is_gone() {
    let redactor = Redactor::builder()
        .known(known(&["one\ntwo"]))
        .build()
        .unwrap();
    for (text, expected) in [
        (
            "token: one\ntwo rest\n  more\nnext: 1",
            "token: [REDACTED] rest\n  [REDACTED]\nnext: 1",
        ),
        (
            "token: one\ntwo token: \"a\n  b\" c\n  d\nnext: 1",
            "token: [REDACTED] token: \"[REDACTED]\n  [REDACTED]\" c\n  [REDACTED]\nnext: 1",
        ),
        (
            "token: | # one\ntwo token = \"a\n  more\nnext: 1",
            "token: | # [REDACTED] token = \"[REDACTED]\n  [REDACTED]\nnext: 1",
        ),
        (
            "token = <<EOT one\ntwo token = \"a\nmore\nEOT\n\"next",
            "token = <<EOT [REDACTED] token = \"[REDACTED]\n[REDACTED]\nEOT\n\"next",
        ),
        (
            "token:\n  one\ntwo a\n  b\nnext: 1",
            "token:\n  [REDACTED]\n  [REDACTED]\nnext: 1",
        ),
        (
            "it's one\ntwo token='a''b\nc' d",
            "it's [REDACTED] token='[REDACTED]\n[REDACTED]' d",
        ),
        (
            "it's\none\ntwo token='a''b\nc' d\nnext",
            "it's\n[REDACTED] token='[REDACTED]\n[REDACTED]' d\nnext",
        ),
        (
            "its one\ntwo token='a''b\nc' d\nnext",
            "its [REDACTED] token='[REDACTED]\n[REDACTED]' d\nnext",
        ),
        (
            "token=one\ntwo\\\nthree\nfour",
            "token=[REDACTED]\\\n[REDACTED]\nfour",
        ),
        ("token=one\ntwo a\\\nthree", "token=[REDACTED] a\\\nthree"),
        (
            "token=\\\n\none\ntwo\nthree",
            "token=\\\n\n[REDACTED]\nthree",
        ),
        (
            "token=\\\n \t\n  a\nthree",
            "token=\\\n \t\n  [REDACTED]\nthree",
        ),
        ("token = \"a\\\n\" b", "token = \"[REDACTED]\n\" b"),
        (
            "token = \"a one\ntwo\" b \"c",
            "token = \"[REDACTED]\" b \"c",
        ),
        (
            "- token: a\n  b\n   c\nd",
            "- token: [REDACTED]\n  b\n   c\nd",
        ),
        (
            "token = <<EOT\none\ntwo\nEOT x\ny",
            "token = <<EOT\n[REDACTED]\n[REDACTED]\n[REDACTED]",
        ),
        ("token: \"a\" b\n  c", "token: \"[REDACTED]\" b\n  c"),
        ("token=one\ntwo a\n  b", "token=[REDACTED] a\n  b"),
        ("token=one\ntwo\n  b", "token=[REDACTED]\n  [REDACTED]"),
        (
            "token:\n- one\ntwo\n- b\n c\nd",
            "token:\n- [REDACTED]\n- [REDACTED]\n [REDACTED]\nd",
        ),
        (
            "token=$(a one\ntwo <<EOT\nb\nEOT\nc",
            "token=[REDACTED]\n[REDACTED]\nEOT\nc",
        ),
        ("token=$(one\ntwo c\nd <<EOT", "token=[REDACTED]\nd <<EOT"),
        (
            "--token <<<\"one\ntwo b\nc\" d",
            "--token <<<[REDACTED]\n[REDACTED]",
        ),
        (
            "token=<<<one\ntwo\\\nb\nc",
            "token=<<<[REDACTED][REDACTED]\n[REDACTED]\nc",
        ),
        (
            "token:one\ntwo\n b\n\n\n c\nd",
            "token:[REDACTED]\n [REDACTED]\n\n\n [REDACTED]\nd",
        ),
    ] {
        assert_eq!(cut_anywhere(&redactor, text), expected, "{text}");
        assert_eq!(redactor.text(expected), expected, "{text}");
    }
}

#[test]
fn a_line_too_long_to_be_read_ends_no_value_that_goes_on() {
    let redactor = Redactor::builder().build().unwrap();
    let text = format!("token = \"a\n{}\" y\nb\" c\n  d", "x".repeat(30));
    for size in 1..=text.len() {
        let stream = redactor.stream().longest_line(20);
        let (out, _) = streamed(stream, text.as_bytes().chunks(size));
        assert_eq!(
            out, "token = \"[REDACTED]\n[REDACTED]\n[REDACTED]\" c\n  d",
            "by {size}"
        );
    }
}
