use super::*;
use crate::redactor::Redactor;
use crate::shape::Shape;
use crate::testing::{Numbers, joined, known};

/// What `stream` answers for `pieces`, put together, and what it reported.
fn streamed<'p>(
    mut stream: Stream,
    pieces: impl IntoIterator<Item = &'p [u8]>,
) -> (String, Report) {
    let mut out = Vec::new();
    for piece in pieces {
        out.extend(stream.push(piece));
    }
    out.extend(stream.finish());
    (String::from_utf8(out).unwrap(), stream.report().clone())
}

fn whole(redactor: &Redactor, text: &str) -> (String, Report) {
    let mut report = Report::default();
    let redacted = redactor.text_reported(text, &mut report).into_owned();
    (redacted, report)
}

#[test]
fn a_credential_is_removed_wherever_the_text_is_cut() {
    let redactor = Redactor::builder()
        .known(known(&["one\ntwo\nthree", "hunter2"]))
        .build()
        .unwrap();
    let text = joined(concat!(
        "started\r\nAuthorization: Bea<>rer abcdef, then\n",
        "\u{e9}\u{e9}n hunter2 one\ntwo\nthree db://u:p@h\n[REDACTED] one\ntwo\n",
        "sk_te<>st_n0tAr3alK3yF0rAny last"
    ));
    let expected = whole(&redactor, &text);
    assert_eq!(expected.1.total(), 5);
    let bytes = text.as_bytes();
    for at in 0..=bytes.len() {
        let pieces = [&bytes[..at], &bytes[at..]];
        assert_eq!(streamed(redactor.stream(), pieces), expected, "cut at {at}");
    }
    for size in 1..40 {
        assert_eq!(
            streamed(redactor.stream(), bytes.chunks(size)),
            expected,
            "in pieces of {size}"
        );
    }
}

#[test]
fn with_known_values_alone_only_their_length_is_held_back() {
    let redactor = Redactor::builder()
        .marker("[X]")
        .shapes(Vec::new())
        .known(known(&["abcd"]))
        .build()
        .unwrap();
    let mut stream = redactor.stream();
    assert_eq!(stream.push(b"0123456ab"), b"01");
    assert_eq!(stream.push(b"cd"), b"23");
    // The marker is written when the value's start is let go of, and once.
    assert_eq!(stream.push(b"01234"), b"456[X]");
    assert_eq!(stream.finish(), b"01234");
}

#[test]
fn with_shapes_a_line_is_held_until_it_ends() {
    let mut stream = Redactor::builder().build().unwrap().stream();
    assert_eq!(stream.push(b"one\ntwo"), b"one\n");
    assert_eq!(stream.push(b" three"), b"");
    assert_eq!(stream.push(b"\n"), b"two three\n");
    assert_eq!(stream.finish(), b"");
}

#[test]
fn a_line_too_long_to_read_whole_becomes_one_marker_however_it_is_cut() {
    let redactor = Redactor::builder()
        .marker("[X]")
        .known(known(&["ab\ncd"]))
        .build()
        .unwrap();
    // A known value may start within such a line, and end after it.
    for (text, expected, reported) in [
        ("12345678", "12345678", 0),
        ("123456789", "[X]", 1),
        ("ok\n123456789\nok", "ok\n[X]\nok", 1),
        ("123456789ab\ncd ok\n", "[X] ok\n", 1),
        ("123456789012345678901234567890\n\n1", "[X]\n\n1", 1),
        ("ab\ncd56789012345\nok", "[X]\nok", 1),
        ("123456789\n123456789", "[X]\n[X]", 2),
        ("[X]456789\nok", "[X]\nok", 1),
    ] {
        for size in 1..=text.len() {
            let stream = redactor.stream().longest_line(8);
            let (out, report) = streamed(stream, text.as_bytes().chunks(size));
            assert_eq!(out, expected, "{text:?} in pieces of {size}");
            assert_eq!(report.total(), reported, "{text:?} in pieces of {size}");
        }
    }
}

#[test]
fn little_of_a_line_that_is_too_long_is_held() {
    let redactor = Redactor::builder()
        .known(known(&["ab\ncd"]))
        .build()
        .unwrap();
    let mut stream = redactor.stream();
    assert_eq!(stream.push(&vec![b'x'; LONGEST]), b"");
    assert_eq!(stream.held.len(), LONGEST);
    assert_eq!(stream.push(b"x"), b"[REDACTED]");
    assert_eq!(stream.held.len(), "ab\ncd[REDACTED]".len());
    assert_eq!(stream.push(&[b'x'; 99]), b"");
    assert_eq!(stream.held.len(), "ab\ncd[REDACTED]".len());
    assert_eq!(stream.report().count("overlong"), 1);
}

#[test]
fn a_stream_that_finished_can_begin_again() {
    let mut stream = Redactor::builder()
        .build()
        .unwrap()
        .stream()
        .longest_line(3);
    assert_eq!(stream.push(b"12345"), b"[REDACTED]");
    assert_eq!(stream.finish(), b"");
    assert_eq!(stream.push(b"123\n"), b"123\n");
}

/// Short texts over a small alphabet, where every value, marker and shape
/// meets every other in every way there is.
#[test]
fn any_text_is_redacted_the_same_whole_twice_and_in_pieces() {
    const PARTS: [&str; 11] = ["a", "b", "c", "#", "[X]", "[", "X", "]", "\n", "\r", "ab"];
    let values = ["ab", "bca", "a\nb", "X", "]a", "b[", "c\n\nc", "aaa"];
    let shapes = [
        Shape::new("run", "#([a-c]+)").unwrap(),
        Shape::new("end", "c$").unwrap(),
        Shape::new("pair", r"b\[?b").unwrap(),
    ];
    let mut numbers = Numbers(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let chosen: Vec<&str> = (0..numbers.below(4))
            .map(|_| values[numbers.below(values.len())])
            .collect();
        let redactor = Redactor::builder()
            .marker("[X]")
            .known(known(&chosen))
            .shapes(shapes[..numbers.below(4)].to_vec())
            .build()
            .unwrap();
        for _ in 0..20 {
            let text: String = (0..numbers.below(14))
                .map(|_| PARTS[numbers.below(PARTS.len())])
                .collect();
            let (once, report) = whole(&redactor, &text);
            assert_eq!(redactor.text(&once), once, "{text:?} without {chosen:?}");

            let mut pieces = Vec::new();
            let mut rest = text.as_bytes();
            while !rest.is_empty() {
                let (piece, after) = rest.split_at(numbers.below(rest.len()) + 1);
                pieces.push(piece);
                rest = after;
            }
            assert_eq!(
                streamed(redactor.stream(), pieces.iter().copied()),
                (once, report),
                "{text:?} without {chosen:?} in {pieces:?}"
            );
        }
    }
}
