//! The lines of a key's body, held until one that is no line of it.

use super::*;
use crate::rules::body::MOST_HELD_BYTES;

#[test]
fn the_lines_of_a_body_are_held_until_one_that_is_not() {
    let redactor = Redactor::builder().build().unwrap();
    let full = format!("{}\n", "QUJD".repeat(16));
    let mut stream = redactor.stream();
    assert_eq!(stream.push(b"a b\n"), b"a b\n");
    for _ in 0..MOST_RUN {
        assert_eq!(stream.push(full.as_bytes()), b"");
    }
    assert_eq!(stream.push(full.as_bytes()), full.as_bytes());
    assert_eq!(stream.held.len(), MOST_RUN * full.len());
    // Any line that ends in a word may be the short last line of a body.
    assert_eq!(stream.push(b"the log goes on\n").len(), full.len());
    assert_eq!(
        stream.push(b"and on.\n").len(),
        (MOST_RUN - 1) * full.len() + 16 + 8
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
/// as the whole text is, and not again for each line held while it arrives:
/// neither for the known values in it, nor for what each line is to a body,
/// nor for the lines too long to be read. Each of those, looked for again in
/// the lines held, is over a hundred lines for each one.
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
    let body = format!("{}\n", "QUJD".repeat(16)).repeat(MOST_RUN);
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
    assert_eq!(stream.push(full.repeat(MOST_RUN).as_bytes()), b"");
    let (first, second) = full.split_at(30);
    assert_eq!(stream.push(first.as_bytes()), b"");
    assert_eq!(stream.push(second.as_bytes()), full.as_bytes());
    let (first, second) = end.split_at(12);
    assert_eq!(stream.push(first.as_bytes()), b"");
    assert_eq!(stream.push(second.as_bytes()), b"[REDACTED]\nafter\n");
    assert_eq!(stream.finish(), b"");

    let text = format!("before\n{}{end}", full.repeat(MOST_RUN + 1));
    let expected = whole(&redactor, &text);
    assert_eq!(expected.0, format!("before\n{full}[REDACTED]\nafter\n"));
    let bytes = text.as_bytes();
    // Where the lines at either end of what is held begin.
    let lines = [0, 1, 2, MOST_RUN - 1, MOST_RUN, MOST_RUN + 1].map(|line| 7 + line * full.len());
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
