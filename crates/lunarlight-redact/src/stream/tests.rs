use lunarlight_testkit::Seeded;

use super::*;
use crate::block::{LONGEST_EDGE, RUN};
use crate::keys::Keys;
use crate::redactor::Redactor;
use crate::rules::body::MOST_HELD_BYTES;
use crate::shape::Shape;
use crate::testing::{joined, known, looks, named};

mod body;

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

/// A known value may be escaped, which writes a byte in as many as six, and
/// an escape is read whole: so much is held, and no more.
#[test]
fn with_known_values_alone_only_their_escaped_length_is_held_back() {
    let redactor = Redactor::builder()
        .marker("[X]")
        .shapes(Vec::new())
        .keys(Keys::none())
        .known(known(&["abcd"]))
        .build()
        .unwrap();
    let reach = 4 * 6 + 12 + 3;
    let mut stream = redactor.stream();
    let text = format!("{}ab", "x".repeat(reach + 2));
    assert_eq!(stream.push(text.as_bytes()), b"xxxx");
    assert_eq!(stream.push(b"cd"), b"xx");
    // The marker is written when the value's start is let go of, and once.
    let after = "y".repeat(reach + 1);
    let shown = format!("{}[X]y", "x".repeat(reach - 4));
    assert_eq!(stream.push(after.as_bytes()), shown.as_bytes());
    assert_eq!(stream.finish(), &after.as_bytes()[1..]);
    // An escape that the reach ends within is held whole.
    let mut stream = redactor.stream();
    let text = format!("x%61{}", "x".repeat(reach - 2));
    assert_eq!(stream.push(text.as_bytes()), b"x");
}

/// `text` redacted whole, and answered the same however a stream is cut.
fn cut_anywhere(redactor: &Redactor, text: &str) -> String {
    let expected = whole(redactor, text);
    let bytes = text.as_bytes();
    for at in 0..=bytes.len() {
        let pieces = [&bytes[..at], &bytes[at..]];
        assert_eq!(streamed(redactor.stream(), pieces), expected, "cut at {at}");
    }
    for size in 1..40 {
        let out = streamed(redactor.stream(), bytes.chunks(size));
        assert_eq!(out, expected, "{text:?} in pieces of {size}");
    }
    expected.0
}

/// A value of another name that starts within what a named marker stands
/// for makes it the plain one, also where the stream let go of its start
/// before it had seen the other.
#[test]
fn a_named_marker_waits_for_what_may_start_within_it() {
    let values = [("A", "abcd"), ("B", "cdef"), ("A", "dgh"), ("B", "fij")];
    let by_bytes = named(&values).keys(Keys::none()).shapes(Vec::new());
    // Enough after them that a stream lets go of each byte in turn.
    let after = " ".repeat(60);
    for redactor in [by_bytes, named(&values)] {
        let redactor = redactor.build().unwrap();
        for (text, expected) in [
            ("abcdef", "[REDACTED]"),
            ("abcd", "[REDACTED:A]"),
            ("abcdgh", "[REDACTED:A]"),
            ("cdefij", "[REDACTED:B]"),
            ("abcdefij", "[REDACTED]"),
            ("abcdabcd", "[REDACTED:A][REDACTED:A]"),
            ("abcdcdef", "[REDACTED:A][REDACTED:B]"),
            ("abcd cdef", "[REDACTED:A] [REDACTED:B]"),
            ("abcdefabcd", "[REDACTED][REDACTED:A]"),
        ] {
            assert_eq!(
                cut_anywhere(&redactor, &format!("x {text}{after}")),
                format!("x {expected}{after}")
            );
            assert_eq!(cut_anywhere(&redactor, text), expected);
        }
    }
}

/// Nothing a marker stands for is held while its name is not settled,
/// however long the values go on overlapping.
#[test]
fn a_named_marker_that_waits_holds_nothing_it_stands_for() {
    let mut stream = named(&[("A", "aaaa")])
        .keys(Keys::none())
        .shapes(Vec::new())
        .build()
        .unwrap()
        .stream();
    // The value escaped, the longest escape and the marker that names it.
    let reach = 4 * 6 + 12 + "[REDACTED:A]".len();
    assert_eq!(stream.push(&[b'x'; 16]), b"");
    // What is before the marker is let go of, and the marker waits.
    assert_eq!(stream.push(&vec![b'a'; reach + 1]), [b'x'; 16]);
    for _ in 0..1_000 {
        assert_eq!(stream.push(b"a"), b"");
        assert_eq!(stream.held.len(), reach);
    }
    assert_eq!(stream.report().total(), 0);
    let mut out = stream.push(&[b' '; 20]);
    out.extend(stream.finish());
    assert_eq!(out, [b"[REDACTED:A]".as_slice(), &[b' '; 20]].concat());
    assert_eq!(stream.report().total(), 1);
}

/// Where lines are read, what is before a marker that waits is read again as
/// it is before a marker in a whole text.
#[test]
fn what_is_before_a_named_marker_that_waits_is_read_again_before_it() {
    let values = [("A", "a\nbcd"), ("B", "cdef")];
    let shapes = [("end", "z$"), ("start", "^y")];
    let shapes = shapes.map(|(name, pattern)| Shape::new(name, pattern).unwrap());
    let redactor = named(&values)
        .keys(Keys::credentials())
        .shapes(shapes.to_vec())
        .build()
        .unwrap();
    let after = "\nx".repeat(20);
    for (text, expected) in [
        ("a\nbcd", "[REDACTED:A]"),
        ("a\nbcdef", "[REDACTED]"),
        ("ok\nxza\nbcdef yz", "ok\nx[REDACTED][REDACTED] y[REDACTED]"),
        ("xz a\nbcdy", "xz [REDACTED:A][REDACTED]"),
    ] {
        let text = format!("{text}{after}");
        let written = cut_anywhere(&redactor, &text);
        assert_eq!(written, format!("{expected}{after}"), "{text:?}");
    }
}

/// A value of several lines whose markers make one line of a whole log: each
/// is shown once its name is settled, and as little is held after a thousand
/// of them as after one.
#[test]
fn a_named_marker_on_every_line_break_holds_no_more_than_one() {
    let redactor = named(&[("A", "a\nb")]).build().unwrap();
    let mut stream = redactor.stream();
    let mut out = stream.push("b a\n".repeat(8).as_bytes());
    let held = stream.held.len();
    for _ in 0..1_000 {
        let shown = stream.push(b"b a\n");
        assert_eq!(String::from_utf8_lossy(&shown), "[REDACTED:A] ");
        assert_eq!(stream.held.len(), held);
        out.extend(shown);
    }
    out.extend(stream.finish());
    let text = "b a\n".repeat(1_008);
    assert_eq!(
        (String::from_utf8(out).unwrap(), stream.report().clone()),
        whole(&redactor, &text)
    );

    let work = |lines: usize| {
        let text = "b a\n".repeat(lines);
        looks(|| drop(streamed(redactor.stream(), text.as_bytes().chunks(4))))
    };
    let (once, twice) = (work(500), work(1_000));
    assert!(twice < once * 5 / 2, "{once} {twice}");
}

/// What eight readings leave goes with its line, whole in a whole text. A
/// stream that let go of what is before the marker of a value of several
/// lines takes out each side that still has something in it by itself,
/// whether the marker is named or not.
#[test]
fn what_the_last_reading_takes_beside_a_value_of_several_lines_is_its_own_side() {
    let after = "\nx".repeat(20);
    let text = format!("ok\nzzzzzzzzza\nbcdy{after}");
    let one = format!("ok\n[REDACTED]{after}");
    for (rules, apart) in [
        (
            named(&[("A", "a\nbcd")]),
            "[REDACTED][REDACTED:A][REDACTED]",
        ),
        (
            Redactor::builder().known(known(&["a\nbcd"])),
            "[REDACTED][REDACTED]",
        ),
    ] {
        let edges = [("end", "z$"), ("start", "^y")]
            .map(|(name, pattern)| Shape::new(name, pattern).unwrap());
        let redactor = rules.shapes(edges.to_vec()).build().unwrap();
        assert_eq!(redactor.text(&text), one);
        assert_eq!(streamed(redactor.stream(), [text.as_bytes()]).0, one);
        let (shown, _) = streamed(redactor.stream(), text.as_bytes().chunks(1));
        assert_eq!(shown, format!("ok\n{apart}{after}"));
    }
}

/// A private key is named by what starts on the line it begins on alone: its
/// marker is written when that line ends.
#[test]
fn a_private_key_is_named_by_the_line_it_begins_on() {
    let begin = joined("-----BEGIN PRIV<>ATE KEY-----");
    let body = "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=";
    let end = joined("-----END PRIV<>ATE KEY-----");
    let whole_of = format!("{begin}\n{body}");
    let past = format!("{begin}\n{body}\nlog abcd");
    let after = "a line of the log\n".repeat(12);
    for (values, text, expected) in [
        (
            vec![("K", "QUJDREVG"), ("A", "abcd"), ("B", "cdef")],
            format!("{begin}\n{body}\n{body}\n{end}\nx abcdef y abcd\n"),
            "[REDACTED]\nx [REDACTED] y [REDACTED:A]\n",
        ),
        (
            vec![("P", whole_of.as_str()), ("K", "QUJDREVG")],
            format!("{begin}\n{body}\n{body}\n{end}\n"),
            "[REDACTED:P]\n",
        ),
        (
            vec![("P", past.as_str()), ("B", "cdef")],
            format!("{past}ef\n"),
            "[REDACTED:P]\n",
        ),
    ] {
        let redactor = named(&values).build().unwrap();
        assert_eq!(
            cut_anywhere(&redactor, &format!("{text}{after}")),
            format!("{expected}{after}")
        );
    }
}

/// Where a key begins and the next line is none of its own, a value of
/// another name on that line still takes the name off the marker.
#[test]
fn a_name_is_not_settled_by_a_key_whose_next_line_is_still_to_come() {
    let redactor = named(&[("A", "a\nb"), ("B", "b"), ("C", "c\nd")])
        .build()
        .unwrap();
    let begin = joined("-----BEGIN PRIV<>ATE KEY-----");
    let after = "\nq".repeat(30);
    for (text, expected) in [
        (format!("{begin}a\nb x{after}"), "[REDACTED] x"),
        (format!("{begin}c\nd x{after}"), "[REDACTED:C] x"),
    ] {
        assert_eq!(cut_anywhere(&redactor, &text), format!("{expected}{after}"));
    }
}

/// A line too long to be read holds more than a name could say, whichever
/// piece it came in.
#[test]
fn a_line_too_long_to_read_is_never_named() {
    let redactor = named(&[("A", "one\ntwo"), ("N", "abcd")]).build().unwrap();
    let long = "x".repeat(40);
    for (text, expected) in [
        (format!("ok\nx abcd{long}\nok"), "ok\n[REDACTED]\nok"),
        (format!("ok one\ntwo{long}\nok"), "ok [REDACTED]\nok"),
        (format!("one\ntwo x{}\nok", " ".repeat(9)), "[REDACTED]\nok"),
        (
            format!("one\ntwo\n{long}\nok"),
            "[REDACTED:A]\n[REDACTED]\nok",
        ),
    ] {
        let mut reported = Vec::new();
        for size in 1..=text.len() {
            let stream = redactor.stream().longest_line(10);
            let (out, report) = streamed(stream, text.as_bytes().chunks(size));
            assert_eq!(out, expected, "{text:?} in pieces of {size}");
            reported.push(report);
        }
        reported.dedup();
        assert_eq!(reported.len(), 1, "{text:?}: {reported:?}");
    }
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
    assert_eq!(stream.held.len(), LONGEST_EDGE);
    assert_eq!(stream.push(&[b'x'; 99]), b"");
    assert_eq!(stream.held.len(), LONGEST_EDGE);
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
    // A key that only a reading after the first found is not open in the
    // next text.
    let mut stream = Redactor::builder()
        .known(known(&["abab"]))
        .build()
        .unwrap()
        .stream();
    let key = joined("ababMIIEvQIB<>ADANBgkqhki\n");
    assert_eq!(stream.push(key.as_bytes()), b"[REDACTED][REDACTED]");
    assert_eq!(stream.finish(), b"");
    assert_eq!(stream.push(b"EvQ\n"), b"EvQ\n");
}

/// Short texts over a small alphabet, where every value, marker and shape
/// meets every other in every way there is.
#[test]
fn any_text_is_redacted_the_same_whole_twice_and_in_pieces() {
    const PARTS: [&str; 17] = [
        "a", "b", "c", "#", "[X]", "[", "X", "]", "\n", "\r", "ab", "%62", "\\u0061", "\\", "%",
        "+", " ",
    ];
    let values = ["ab", "bca", "a\nb", "X", "]a", "b[", "c\n\nc", "aaa", "a b"];
    let shapes = [
        Shape::new("run", "#([a-c]+)").unwrap(),
        Shape::new("end", "c$").unwrap(),
        Shape::new("pair", r"b\[?b").unwrap(),
    ];
    let mut numbers = Seeded::new(0x9E37_79B9_7F4A_7C15);
    for _ in 0..300 {
        let chosen: Vec<&str> = (0..numbers.below(4))
            .map(|_| values[numbers.below(values.len())])
            .collect();
        let redactor = Redactor::builder()
            .marker("[X]")
            .known(known(&chosen))
            .keys(Keys::none())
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

/// Pieces of real text, put together in ways nobody writes it.
#[test]
fn keys_and_private_keys_are_redacted_the_same_whole_twice_and_in_pieces() {
    const PARTS: [&str; 36] = [
        "-----BEGIN RSA PRIV<>ATE KEY-----",
        "-----END RSA PRIV<>ATE KEY-----",
        "QUJDRA==",
        "log |",
        "\n",
        "\n",
        "\r\n",
        "\\n",
        " ",
        " ",
        "[REDACTED]",
        "hunter2",
        "password",
        "api_key",
        "\"token\"",
        "=",
        ": ",
        ":",
        "\"",
        "\\\"",
        "&",
        ";",
        "{",
        "]",
        "one\ntwo",
        "Version: 1",
        "Authorization: ",
        "Token",
        "a=\"b",
        "dek",
        "<token>",
        "</token>",
        " --password ",
        "curl -u a:b",
        "secret: |\n  ",
        "\n    ",
    ];
    let redactor = Redactor::builder()
        .known(known(&["one\ntwo", "QUJD"]))
        .build()
        .unwrap();
    let mut numbers = Seeded::new(0x2545_F491_4F6C_DD1D);
    for _ in 0..1_500 {
        let text: String = (0..numbers.below(16))
            .map(|_| joined(PARTS[numbers.below(PARTS.len())]))
            .collect();
        let (once, report) = whole(&redactor, &text);
        assert_eq!(redactor.text(&once), once, "{text:?}");
        let size = numbers.below(9) + 1;
        assert_eq!(
            streamed(redactor.stream(), text.as_bytes().chunks(size)),
            (once, report),
            "{text:?} in pieces of {size}"
        );
        let short = |size| {
            streamed(
                redactor.stream().longest_line(40),
                text.as_bytes().chunks(size),
            )
        };
        assert_eq!(short(size), short(999), "{text:?} in pieces of {size}");
    }
}

#[test]
fn nothing_of_a_private_key_is_held_however_long_it_is() {
    let mut stream = Redactor::builder().build().unwrap().stream();
    assert_eq!(
        stream.push(joined("a\n-----BEGIN PRIV<>ATE KEY-----\n").as_bytes()),
        b"a\n[REDACTED]"
    );
    for _ in 0..1_000 {
        assert_eq!(stream.push(b"QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=\n"), b"");
        assert_eq!(stream.held, b"");
    }
    assert_eq!(stream.push(b"the log goes on\n"), b"the log goes on\n");
    assert_eq!(stream.report().total(), 1);
    assert_eq!(
        stream.push(joined("-----BEGIN PRIV<>ATE KEY-----\n").as_bytes()),
        b"[REDACTED]"
    );
    assert_eq!(stream.finish(), b"");
    assert_eq!(stream.push(b"another\n"), b"another\n");
}

/// The line is too long to hold, and what is after it is the key.
#[test]
fn a_private_key_that_begins_in_a_line_too_long_is_followed_wherever_it_is_cut() {
    let redactor = Redactor::builder().build().unwrap();
    let body = "QUJD".repeat(16);
    let before = "x ".repeat(60);
    let begin = joined("-----BEGIN RSA PRIV<>ATE KEY-----");
    let end = joined("-----END RSA PRIV<>ATE KEY-----");
    let after = "y ".repeat(60);
    for (text, expected) in [
        (
            format!("a\n{before}{begin}\n{body}\nQUI=\n{end}\nb c"),
            "a\n[REDACTED]\nb c",
        ),
        (
            format!("{before}{begin}{after}\r\n{body}\r\n{end}\r\nb c"),
            "[REDACTED]\r\nb c",
        ),
        (
            format!("{before}{begin}\n1 w {body}\n1 w QUI=\n1 w {end}\nb c"),
            "[REDACTED]\nb c",
        ),
        (
            format!("{before}{begin} [REDACTED] {after}\n{body}\nb c"),
            "[REDACTED]b c",
        ),
        (
            format!("{before}{begin}{body}{end}{after}\nword\n"),
            "[REDACTED]\nword\n",
        ),
    ] {
        let bytes = text.as_bytes();
        let stream = || redactor.stream().longest_line(100);
        for at in 0..=bytes.len() {
            let pieces = [&bytes[..at], &bytes[at..]];
            let (out, report) = streamed(stream(), pieces);
            assert_eq!(out, expected, "{text:?} cut at {at}");
            assert_eq!(report.total(), 1, "{text:?} cut at {at}");
        }
        for size in 1..80 {
            let (out, _) = streamed(stream(), bytes.chunks(size));
            assert_eq!(out, expected, "{text:?} in pieces of {size}");
        }
    }
}

#[test]
fn without_the_shape_no_private_key_is_followed() {
    let redactor = Redactor::builder().shapes(Vec::new()).build().unwrap();
    let text = joined("12345678 -----BEGIN PRIV<>ATE KEY-----\nQUJD\n");
    let (out, _) = streamed(redactor.stream().longest_line(8), [text.as_bytes()]);
    assert_eq!(out, "[REDACTED]\nQUJD\n");
}

#[test]
fn a_line_in_many_pieces_is_not_read_again_for_each() {
    let redactor = Redactor::builder()
        .known(known(&["one\ntwo"]))
        .build()
        .unwrap();
    let work = |length: usize| {
        let text = "a word ".repeat(length);
        looks(|| drop(streamed(redactor.stream(), text.as_bytes().chunks(1))))
    };
    let (once, twice) = (work(500), work(1_000));
    assert!(twice < once * 5 / 2, "{once} {twice}");
}

/// Where a private key can be found, a stream reads what it wrote again as
/// often as the whole text is read, and what is left after the last reading
/// goes as a line, however the text is cut.
#[test]
fn a_stream_reads_again_as_often_as_the_whole_text_where_a_key_can_be_found() {
    let mut shapes = Shape::standard().unwrap();
    shapes.push(Shape::new("end", "x$").unwrap());
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(shapes)
        .build()
        .unwrap();
    let text = "ok\naxxxxxxxx\nok\naxxxxxxxxx\nok";
    let expected = whole(&redactor, text);
    let eight = "[REDACTED]".repeat(8);
    assert_eq!(expected.0, format!("ok\na{eight}\nok\n[REDACTED]\nok"));
    let bytes = text.as_bytes();
    for at in 0..=bytes.len() {
        let pieces = [&bytes[..at], &bytes[at..]];
        assert_eq!(streamed(redactor.stream(), pieces), expected, "cut at {at}");
    }
    for size in 1..8 {
        let pieces = bytes.chunks(size);
        assert_eq!(
            streamed(redactor.stream(), pieces),
            expected,
            "in pieces of {size}"
        );
    }
}

/// A key that only the third reading finds goes on into the lines after it
/// in a stream too, where the second reading finds nothing in them: the
/// first removes a known value, the second a `z` that is then at the start
/// of what follows the marker, and the third finds a body there.
#[test]
fn a_body_found_only_by_the_third_reading_goes_on_into_the_lines_after_it() {
    let mut shapes = Shape::standard().unwrap();
    shapes.push(Shape::new("start", "^z").unwrap());
    let redactor = Redactor::builder()
        .shapes(shapes)
        .known(known(&["abab"]))
        .build()
        .unwrap();
    let text = joined("ababzMIIEvQIB<>ADANBgkqhki\nEvQ\na b c");
    let expected = whole(&redactor, &text);
    assert_eq!(expected.0, "[REDACTED][REDACTED][REDACTED]a b c");
    let bytes = text.as_bytes();
    for at in 0..=bytes.len() {
        let pieces = [&bytes[..at], &bytes[at..]];
        assert_eq!(streamed(redactor.stream(), pieces), expected, "cut at {at}");
    }
}

/// What the first reading wrote is read again, where a private key can be
/// found, only as far as a reading finds something or holds something: a
/// text with nothing in it is read again once, and not as often as a text
/// can be. A stream looks along it a few times more than a whole text is
/// read, and each reading again would be one time more.
#[test]
fn what_nothing_is_found_in_is_read_again_once() {
    let redactor = Redactor::builder().build().unwrap();
    let text = "a plain line\n".repeat(200);
    let whole = looks(|| drop(redactor.text(&text)));
    let pieces = text.as_bytes().chunks(13);
    let streamed = looks(|| drop(streamed(redactor.stream(), pieces)));
    assert!(streamed < whole * 6, "{whole} {streamed}");
}

/// What is kept of a line too long to read is enough for the longest edge, cut
/// anywhere.
#[test]
fn the_longest_edge_is_followed_in_a_line_too_long_wherever_it_is_cut() {
    let redactor = Redactor::builder().build().unwrap();
    let label = "A".repeat(16);
    let begin = joined(&format!("-----BEGIN {label} {label} PRIV<>ATE KEY-----"));
    let text = format!("{}{begin}\nQUJD\nb c", "x ".repeat(80));
    let bytes = text.as_bytes();
    for at in 100..text.find('\n').unwrap() {
        let pieces = [&bytes[..at], &bytes[at..]];
        let (out, _) = streamed(redactor.stream().longest_line(100), pieces);
        assert_eq!(out, "[REDACTED]b c", "cut at {at}");
    }
}

/// What a line says at its start, a stream knows at its end, however long it is
/// up to the longest line it holds.
#[test]
fn a_long_line_is_read_whole() {
    let redactor = Redactor::builder().build().unwrap();
    let text = format!("curl {}-u admin:pass1234", "a ".repeat(1_000));
    let expected = whole(&redactor, &text);
    assert!(expected.0.ends_with(" -u [REDACTED]"));
    let pieces = text.as_bytes().chunks(7);
    assert_eq!(streamed(redactor.stream(), pieces), expected);
}

/// Read again from within a line, a key is not at its margin, and the lines
/// below it are no value of it.
#[test]
fn a_line_read_again_opens_no_block() {
    let redactor = Redactor::builder()
        .known(known(&["one\ntwo", "QUJD"]))
        .build()
        .unwrap();
    let text = " a=\"b&one\ntwo secret: |\n  Token";
    let expected = whole(&redactor, text);
    let pieces = text.as_bytes().chunks(1);
    assert_eq!(streamed(redactor.stream(), pieces), expected);
}

/// A marker that is already there is let go of with what is before it, and
/// nothing after it is.
#[test]
fn what_follows_a_marker_waits() {
    let redactor = Redactor::builder()
        .shapes(Vec::new())
        .keys(Keys::none())
        .known(known(&["hunter2"]))
        .build()
        .unwrap();
    let text = format!("hunter2 {}[REDACTED]{}", "a".repeat(30), "b".repeat(10));
    let expected = whole(&redactor, &text);
    assert_eq!(streamed(redactor.stream(), [text.as_bytes()]), expected);
}

#[test]
fn the_lines_of_a_body_are_held_until_one_that_is_not() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let mut stream = redactor.stream();
    assert_eq!(stream.push(b"a b\n"), b"a b\n");
    for _ in 0..RUN {
        assert_eq!(stream.push(full.as_bytes()), b"");
    }
    assert_eq!(stream.push(full.as_bytes()), full.as_bytes());
    assert_eq!(stream.held.len(), RUN * full.len());
    // Any line that ends in a word may be the short last line of a body.
    assert_eq!(stream.push(b"the log goes on\n").len(), full.len());
    assert_eq!(
        stream.push(b"and on.\n").len(),
        (RUN - 1) * full.len() + 16 + 8
    );
    let mut stream = redactor.stream();
    assert_eq!(stream.push(full.as_bytes()), b"");
    let end = joined("-----END PRIV<>ATE KEY-----\n");
    assert_eq!(stream.push(end.as_bytes()), b"[REDACTED]\n");
}

#[test]
fn the_lines_of_a_body_are_read_back_once_for_each_line() {
    let redactor = Redactor::builder().build().unwrap();
    let work = |length: usize| {
        let text = format!(
            "{}{}",
            format!("{}\n", "QUJD".repeat(16)).repeat(64),
            "a ".repeat(length)
        );
        looks(|| drop(streamed(redactor.stream(), text.as_bytes().chunks(1))))
    };
    let (once, twice) = (work(2_000), work(4_000));
    assert!(twice < once * 5 / 2, "{once} {twice}");
}

/// A body of many lines, one to each piece, is looked through about as often
/// as the whole text is, and not again for each line held while it arrives.
#[test]
fn a_body_of_many_lines_is_looked_through_once_however_it_arrives() {
    let redactor = Redactor::builder().build().unwrap();
    let text = format!("{}\n", "QUJD".repeat(16)).repeat(10_000);
    let mut whole_text = (String::new(), Report::default());
    let once = looks(|| whole_text = whole(&redactor, &text));
    let lines = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    let mut pieces = (String::new(), Report::default());
    let work = looks(|| pieces = streamed(redactor.stream(), lines));
    assert_eq!(pieces, whole_text);
    assert!(work < once * 12, "{once} {work}");
}

/// A stream holds no more than [`MOST_HELD_BYTES`] of a body of long lines,
/// and shows none of it: of a line it lets go of before the end arrives, the
/// marker stands in for the word.
#[test]
fn a_stream_holds_a_body_of_long_lines_to_a_bound_and_shows_none_of_it() {
    let redactor = Redactor::builder().build().unwrap();
    let line = format!("{}\n", "QUJD".repeat(500));
    let end = joined("-----END PRIV<>ATE KEY-----\n");
    let mut stream = redactor.stream();
    let mut out = Vec::new();
    for _ in 0..40 {
        out.extend(stream.push(line.as_bytes()));
        assert!(stream.held.len() <= MOST_HELD_BYTES + line.len());
    }
    let early = 40 - MOST_HELD_BYTES / line.len();
    assert_eq!(String::from_utf8_lossy(&out), "[REDACTED]\n".repeat(early));
    out.extend(stream.push(end.as_bytes()));
    out.extend(stream.finish());
    assert_eq!(
        String::from_utf8_lossy(&out),
        "[REDACTED]\n".repeat(early + 1)
    );
    assert_eq!(stream.report().count("overlong"), 8);
    assert_eq!(stream.report().count("shape:private_key"), 1);
    // Where the lines fit, the stream answers as the whole text does.
    let text = line.repeat(30) + &end;
    let pieces = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    assert_eq!(streamed(redactor.stream(), pieces), whole(&redactor, &text));
}

/// A known value right before the start of a private key hides the key from
/// the first reading, and a later one finds it. The words of its lines that
/// a stream lets go of past what it holds are read by every reading first,
/// so the key goes on over the lines after them, as in the whole text.
#[test]
fn a_key_a_later_reading_finds_in_lines_let_go_of_takes_the_lines_after_it() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .build()
        .unwrap();
    let line = format!("{}\n", "QUJD".repeat(500));
    let text = joined("log hunter2MIIEvQIB<>ADANBgQUJD\n") + &line.repeat(40);
    let pieces = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    let (out, report) = streamed(redactor.stream(), pieces);
    assert_eq!(out, "log [REDACTED][REDACTED]");
    assert_eq!((out, report), whole(&redactor, &text));
    // A word let go of beside what a rule took is the marker beside its own.
    let text = format!("hunter2 {line}") + &line.repeat(39);
    let pieces = text.as_bytes().split_inclusive(|byte| *byte == b'\n');
    let (out, report) = streamed(redactor.stream(), pieces);
    let early = "[REDACTED]\n".repeat(7);
    assert_eq!(
        out,
        format!("[REDACTED] [REDACTED]\n{early}{}", line.repeat(32))
    );
    assert_eq!(report.count("overlong"), 8);
    // And at the start of a word, within one and at its end, with all the
    // words at once.
    let body = "QUJD".repeat(499);
    let rest = line.repeat(36);
    let text = format!("{line}hunter2{body}\nQUJDhunter2{body}\n{body}hunter2\n{rest}");
    let (out, report) = streamed(redactor.stream(), [text.as_bytes()]);
    let marked = "[REDACTED]\n[REDACTED][REDACTED]\n[REDACTED][REDACTED][REDACTED]\n";
    let ends = "[REDACTED][REDACTED]\n".to_owned() + &"[REDACTED]\n".repeat(4);
    assert_eq!(out, format!("{marked}{ends}{}", line.repeat(32)));
    assert_eq!(report.count("known"), 3);
    assert_eq!(report.count("overlong"), 9);
    // And so is one after where the key ends, in what a later reading
    // starts to write past it.
    let key = joined("log hunter2MIIEvQIB<>ADANBgQUJD\n");
    let rest = joined("-----END PRIV<>ATE KEY-----\n") + &line.repeat(40);
    let (out, report) = streamed(redactor.stream(), [key.as_bytes(), rest.as_bytes()]);
    let marked = "log [REDACTED][REDACTED]\n[REDACTED]\n";
    assert_eq!(out, format!("{marked}{early}{}", line.repeat(32)));
    assert_eq!(report.count("overlong"), 8);
    assert_eq!(report.count("shape:private_key"), 1);
}

/// While the line after a held body arrives in pieces, the body is not read
/// back again for each of them: once more would cost more than all of them.
#[test]
fn a_held_body_is_not_read_back_for_each_piece_after_it() {
    let redactor = Redactor::builder().build().unwrap();
    let body = format!("{}\n", "QUJD".repeat(16)).repeat(RUN);
    let line = "a ".repeat(500);
    let mut stream = redactor.stream();
    assert_eq!(stream.push(body.as_bytes()), b"");
    let work = looks(|| {
        for piece in line.as_bytes().chunks(1) {
            assert_eq!(stream.push(piece), b"");
        }
    });
    assert!(work > 0);
    assert!(work < body.len(), "{work}");
}

/// A stream holds back as many lines of a body as an end runs back over and
/// no more, wherever the pieces end: at the last of them, or within the line
/// after it or the end.
#[test]
fn a_body_is_held_back_to_the_line_wherever_its_pieces_end() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let end = joined("-----END PRIV<>ATE KEY-----\nafter\n");
    let mut stream = redactor.stream();
    assert_eq!(stream.push(b"before\n"), b"before\n");
    assert_eq!(stream.push(full.repeat(RUN).as_bytes()), b"");
    let (first, second) = full.split_at(30);
    assert_eq!(stream.push(first.as_bytes()), b"");
    assert_eq!(stream.push(second.as_bytes()), full.as_bytes());
    let (first, second) = end.split_at(12);
    assert_eq!(stream.push(first.as_bytes()), b"");
    assert_eq!(stream.push(second.as_bytes()), b"[REDACTED]\nafter\n");
    assert_eq!(stream.finish(), b"");

    let text = format!("before\n{}{end}", full.repeat(RUN + 1));
    let expected = whole(&redactor, &text);
    assert_eq!(expected.0, format!("before\n{full}[REDACTED]\nafter\n"));
    let bytes = text.as_bytes();
    // Where the lines at either end of what is held begin.
    let lines = [0, 1, 2, RUN - 1, RUN, RUN + 1].map(|line| 7 + line * full.len());
    for at in lines.into_iter().flat_map(|at| [at - 1, at, at + 1]) {
        let pieces = [&bytes[..at], &bytes[at..]];
        assert_eq!(streamed(redactor.stream(), pieces), expected, "cut at {at}");
    }
    for size in [1, 64, 65, 66] {
        let pieces = bytes.chunks(size);
        assert_eq!(
            streamed(redactor.stream(), pieces),
            expected,
            "in pieces of {size}"
        );
    }
}

#[test]
fn the_lines_of_a_key_that_began_are_not_held_as_a_body() {
    let mut stream = Redactor::builder().build().unwrap().stream();
    let full = format!("{}\n", "QUJD".repeat(16));
    let begin = joined("-----BEGIN PRIV<>ATE KEY-----\n");
    assert_eq!(stream.push(begin.as_bytes()), b"[REDACTED]");
    for _ in 0..3 {
        assert_eq!(stream.push(full.as_bytes()), b"");
        assert_eq!(stream.held, b"");
    }
    let mut stream = Redactor::builder().build().unwrap().stream();
    let text = format!("{begin}{full}{full}");
    assert_eq!(stream.push(text.as_bytes()), b"[REDACTED]");
    assert_eq!(stream.push(full.as_bytes()), b"");
    assert_eq!(stream.held, b"");
}

/// A body that only a second reading finds, once a known value before it
/// is removed, goes on into the lines after it as far as they read as its
/// own, as it does in the whole text, however the text is cut. The lines
/// that may be of it are held until it is known.
#[test]
fn a_body_found_only_when_read_again_goes_on_into_the_lines_after_it() {
    let redactor = Redactor::builder().known(known(&["abab"])).build().unwrap();
    let text = joined("x\nababMIIEvQIB<>ADANBgkqhki\nEvQ\nAAAA\na b c\nlast");
    let expected = whole(&redactor, &text);
    assert_eq!(expected.0, "x\n[REDACTED][REDACTED]a b c\nlast");
    let bytes = text.as_bytes();
    for size in 1..=bytes.len() {
        assert_eq!(
            streamed(redactor.stream(), bytes.chunks(size)),
            expected,
            "in pieces of {size}"
        );
    }
    for first in 0..=bytes.len() {
        for second in first..=bytes.len() {
            let pieces = [&bytes[..first], &bytes[first..second], &bytes[second..]];
            assert_eq!(
                streamed(redactor.stream(), pieces),
                expected,
                "cut at {first} and {second}"
            );
        }
    }
    let mut stream = redactor.stream();
    let mut shown = stream.push(joined("ababMIIEvQIB<>ADANBgkqhki\nEvQ\n").as_bytes());
    assert!(!shown.windows(3).any(|three| three == b"EvQ"), "{shown:?}");
    shown.extend(stream.finish());
    assert_eq!(shown, b"[REDACTED][REDACTED]");
}

#[test]
fn a_word_cut_where_a_line_too_long_is_forgotten_begins_no_body() {
    let redactor = Redactor::builder().build().unwrap();
    // What is kept of the line starts at the `M`, which the `A` before it
    // keeps from beginning a body in the line as a whole.
    let begun = joined("a AMIIEvQIB<>AD ");
    let text = format!("{begun}{}\nb c", "y".repeat(LONGEST_EDGE));
    let bytes = text.as_bytes();
    let stream = || redactor.stream().longest_line(24);
    assert_eq!(streamed(stream(), [bytes]).0, "[REDACTED]\nb c");
    for at in 0..=bytes.len() {
        let (out, _) = streamed(stream(), [&bytes[..at], &bytes[at..]]);
        assert_eq!(out, "[REDACTED]\nb c", "cut at {at}");
    }
    for size in 1..bytes.len() {
        let (out, _) = streamed(stream(), bytes.chunks(size));
        assert_eq!(out, "[REDACTED]\nb c", "in pieces of {size}");
    }
}

#[test]
fn a_line_too_long_after_one_that_was_cut_is_read_from_its_start() {
    let redactor = Redactor::builder().build().unwrap();
    // The key that begins the second line goes on into the line after it,
    // which only the start of the second line tells. The first ends as no
    // body does, so it is let go of before the second begins.
    let text = joined(&format!(
        "{}.\nMIIEvQIB<>ADANBgkq{}\n{}\nb c",
        "x".repeat(100),
        "Q".repeat(60),
        "QUJD".repeat(16),
    ));
    let bytes = text.as_bytes();
    let stream = || redactor.stream().longest_line(70);
    let once = streamed(stream(), [bytes]);
    assert_eq!(once.0, "[REDACTED]\n[REDACTED]b c");
    for size in 1..bytes.len() {
        assert_eq!(
            streamed(stream(), bytes.chunks(size)),
            once,
            "in pieces of {size}"
        );
    }
}
