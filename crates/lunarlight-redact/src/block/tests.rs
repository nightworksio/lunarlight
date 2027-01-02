use super::*;
use crate::shape::compiled;
use crate::testing::joined;

fn read(line: &str, before: usize) -> Line {
    Lines::new()
        .unwrap()
        .read(line.as_bytes(), &mut Open(Some(before)))
}

#[test]
fn a_line_of_a_key_is_one_word_of_its_body() {
    for line in [
        "QUJD+/==",
        "    QUJD",
        "",
        " \t",
        "'QUJD\\n',",
        "Proc-Type: 4,ENCRYPTED",
        "web | Version: 1",
    ] {
        assert_eq!(read(line, 0), Line::Within, "{line}");
    }
    for line in ["two words", "ended.", "Conversion: 1", "-----BEGIN X-----"] {
        assert_eq!(read(line, 0), Line::Outside, "{line}");
    }
}

#[test]
fn a_log_puts_the_same_words_before_each_line() {
    assert_eq!(read("12:00 web QUJD", 2), Line::Within);
    assert_eq!(read("12:00 web", 2), Line::Within);
    assert_eq!(read("QUJD", 2), Line::Within);
    assert_eq!(read("12:00 web the key", 2), Line::Outside);
    assert_eq!(read("12:00 web ended.", 2), Line::Outside);
    assert_eq!(read("ended.", 1), Line::Outside);
}

#[test]
fn a_key_ends_where_it_says() {
    let end = joined("x -----END PRIV<>ATE KEY----- y");
    assert_eq!(read(&end, 0), Line::Last(27));
    assert_eq!(read("-----END CERTIFICATE-----", 0), Line::Outside);
}

#[test]
fn a_key_is_open_where_its_line_ends_before_it_does() {
    let lines = Lines::new().unwrap();
    let found = |line: &str| {
        let (found, open) = lines.found(joined(line).as_bytes());
        let ends: Vec<_> = found.iter().map(|key| (key.start, key.end)).collect();
        (ends, open)
    };
    let begin = "-----BEGIN PRIV<>ATE KEY-----";
    let end = "-----END PRIV<>ATE KEY-----";
    let open = Some(Open(Some(2)));
    assert_eq!(found(&format!("12:00 web {begin}")), (vec![(10, 37)], open));
    assert_eq!(
        found(&format!("12:00 web {begin} x")),
        (vec![(10, 38)], None)
    );
    assert_eq!(found(&format!("{begin}QUJD{end} x")), (vec![(0, 56)], None));
    assert_eq!(
        found(&format!("{end}{begin}QUJD{begin}{end}{begin}")),
        (vec![(25, 108), (108, 135)], Some(Open(Some(9))))
    );
    assert_eq!(found(&format!("{begin}{begin}")).0, [(0, 27), (27, 54)]);
    assert_eq!(found(end), (vec![], None));
}

#[test]
fn a_line_of_a_key_tells_what_stands_before_the_others() {
    let lines = Lines::new().unwrap();
    let body = "QUJD".repeat(16);
    for (line, learned) in [
        (format!("12:00 web {body}"), Some(2)),
        (body, Some(0)),
        ("12:00 web Proc-Type: 4,ENCRYPTED".to_owned(), Some(2)),
        ("QUJD".to_owned(), None),
        (String::new(), None),
    ] {
        let mut open = Open(None);
        assert_eq!(lines.read(line.as_bytes(), &mut open), Line::Within);
        assert_eq!(open, Open(learned), "{line}");
    }
    let mut open = Open(None);
    assert_eq!(lines.read(b"12:00 web QUJD", &mut open), Line::Outside);
}

#[test]
fn a_line_that_is_not_read_says_which_edge_was_last() {
    let lines = Lines::new().unwrap();
    let passed = |text: &str, open| lines.passed(joined(text).as_bytes(), false, open);
    let begin = "-----BEGIN RSA PRIV<>ATE KEY-----";
    let end = "-----END RSA PRIV<>ATE KEY-----";
    let open = Some(Open(Some(3)));
    assert_eq!(passed(&format!("x {begin} y"), None), Some(Open(None)));
    assert_eq!(passed(&format!("{begin}{end}"), open), None);
    assert_eq!(passed(&format!("{end}{begin}"), open), Some(Open(None)));
    assert_eq!(passed("-----BEGIN CERTIFICATE-----", None), None);
    assert_eq!(passed("xyz", open), open);
    assert_eq!(passed("MIIEvQIB<>ADANBgkq", None), Some(Open(None)));
}

#[test]
fn an_edge_at_the_start_of_what_is_kept_of_a_line_is_passed_over() {
    let lines = Lines::new().unwrap();
    let cut = |text: &str, open| lines.passed(joined(text).as_bytes(), true, open);
    let begin = "-----BEGIN RSA PRIV<>ATE KEY-----";
    let end = "-----END RSA PRIV<>ATE KEY-----";
    let open = Some(Open(Some(3)));
    // A word the line began before the cut is no body that begins.
    assert_eq!(cut("MIIEvQIB<>ADANBgkq", None), None);
    assert_eq!(cut("AMIIEvQIB<>ADANBgkq", None), None);
    assert_eq!(cut(" MIIEvQIB<>ADANBgkq", None), Some(Open(None)));
    // What the edge at the cut says was said when it was read whole.
    assert_eq!(cut(begin, None), None);
    assert_eq!(cut(end, open), open);
    assert_eq!(cut(&format!("{end}{begin}"), None), Some(Open(None)));
    assert_eq!(cut(&format!("{begin}{end}"), open), None);
}

#[test]
fn the_longest_edge_is_as_long_as_an_edge_can_be() {
    let label = "A".repeat(16);
    let longest = joined(&format!("-----BEGIN {label} {label} PRIV<>ATE KEY"));
    let edge = compiled(NAME, PATTERN).unwrap();
    assert_eq!(edge.find(longest.as_bytes()).unwrap().len(), longest.len());
    assert_eq!(MOST_EDGE_BYTES, longest.len());
    let longer = joined(&format!("-----BEGIN A{label} {label} PRIV<>ATE KEY"));
    assert!(!edge.is_match(longer.as_bytes()));
}

#[test]
fn a_body_begins_with_no_line_before_it_as_only_a_private_key_does() {
    let lines = Lines::new().unwrap();
    for start in [
        "MIIEvQIB<>ADANBgkq",
        "MIIBVAIB<>ADANBgkq",
        "MIICXgIB<>ADCCAjcG",
        "MIIEowIB<>AAKCAQEA",
        "MIIBOgIB<>AAJBAL",
        "MIGHAgEA<>MBMGByqG",
        "MIHuAgEA<>MBAGByqG",
        "MC4CAQAw<>BQYDK2Vw",
        "MHcCAQEE<>IP9USn",
        "MIGkAgEB<>BDCkTI",
        "MIHcAgEB<>BEIBjH",
        "MF8CAQEE<>GMPMH6",
        "b3BlbnNz<>aC1rZXktdjEAAAAA",
    ] {
        let start = joined(start);
        let (found, open) = lines.found(start.as_bytes());
        assert_eq!(found, vec![0..start.len()], "{start}");
        assert_eq!(open, Some(Open(Some(0))), "{start}");
        let quoted = format!("key = \"{start}\";");
        let (found, open) = lines.found(quoted.as_bytes());
        assert_eq!(found, vec![7..7 + start.len()], "{quoted}");
        assert_eq!(open, None, "{quoted}");
    }
    // Certificates, requests, public keys and keys that are sealed, and a
    // start within a word.
    for other in [
        "MIIC+TCCAeGgAwIBAgIU",
        "MIIDrTCCA1oCAQAwDDEK",
        "MIIBIjANBgkqhkiG9w0B",
        "MCowBQYDK2VwAyEA",
        "MIIFNTBfBgkqhkiG9w0B",
        "xMIIEvQIBADANBgkq",
    ] {
        assert_eq!(lines.found(other.as_bytes()), (vec![], None), "{other}");
    }
}

#[test]
fn a_body_after_a_beginning_is_of_the_key_that_began() {
    let lines = Lines::new().unwrap();
    let line = joined("-----BEGIN PRIV<>ATE KEY-----MIIEvQIB<>ADANBgkq");
    assert_eq!(lines.found(line.as_bytes()).0, vec![0..line.len()]);
    let line = joined(
        "-----BEGIN PRIV<>ATE KEY-----MIIEvQIB<>ADAN-----END PRIV<>ATE KEY----- MIIEvQIB<>ADAN",
    );
    assert_eq!(lines.found(line.as_bytes()).0, [0..64, 65..77]);
}

/// A body that the key before it stops short of is a key of its own, and
/// it is that key that goes on into the lines after it.
#[test]
fn a_body_the_key_before_it_stops_short_of_begins_a_key() {
    let lines = Lines::new().unwrap();
    let body = joined("MIIEvQIB<>ADANBgkqhki");
    let glued = format!("{body}``{body}");
    let open = Some(Open(Some(1)));
    assert_eq!(lines.found(glued.as_bytes()), (vec![0..19, 21..40], open));
    let spaced = format!("{body} {body}");
    assert_eq!(lines.found(spaced.as_bytes()), (vec![0..20, 20..39], open));
    let begun = joined(&format!("-----BEGIN PRIV<>ATE KEY----- x {body}"));
    let open = Some(Open(Some(4)));
    assert_eq!(lines.found(begun.as_bytes()), (vec![0..28, 30..49], open));
}

/// A header in a line is read before a word of the body, and its value goes
/// on past up to four dashes, the last of them before a backslash or at the
/// end of the line as well, to a backslash or to the end of the line, and
/// stops at the five dashes an edge begins with.
#[test]
fn a_header_goes_on_to_a_backslash_or_to_the_next_edge() {
    let lines = Lines::new().unwrap();
    let begin = joined("-----BEGIN RSA PRIV<>ATE KEY-----");
    let values = [
        "Proc-Type: 4,ENCRYPTED\\nDEK-Info: AES-128-CBC,00FF\\nQUJD",
        "Comment: a--",
        "Comment: a----b",
        "Comment: a-\\nQUJD",
    ];
    for value in values {
        let line = format!("{begin}\\n{value}");
        let (found, open) = lines.found(line.as_bytes());
        let whole = Range {
            start: 0,
            end: line.len(),
        };
        assert_eq!(found, [whole], "{value}");
        assert_eq!(open, Some(Open(Some(0))), "{value}");
    }
    let next = format!("{begin}\\nComment: a {begin} b");
    let second = next.len() - begin.len() - 2;
    let found = vec![0..second, second..second + begin.len() + 1];
    assert_eq!(lines.found(next.as_bytes()), (found, None));
}

#[test]
fn an_end_that_is_first_in_its_line_is_told() {
    let lines = Lines::new().unwrap();
    let end = joined("'-----END PRIV<>ATE KEY-----';");
    assert_eq!(lines.first_end(end.as_bytes()), Some(1..26));
    let closed = joined("-----BEGIN PRIV<>ATE KEY-----QUJD-----END PRIV<>ATE KEY-----");
    assert_eq!(lines.first_end(closed.as_bytes()), None);
    assert_eq!(lines.first_end(b"QUJD"), None);
}

#[test]
fn a_line_of_a_body_says_where_its_word_is() {
    let lines = Lines::new().unwrap();
    assert_eq!(lines.body(b"12:00 web QUJD ", 2), Some(10..14));
    assert_eq!(lines.body(b"\tQUJD", 2), Some(1..5));
    assert_eq!(lines.body(b"12:00 QUJD", 2), None);
    assert_eq!(lines.body(b"ended.", 0), None);
    assert_eq!(lines.body(b"", 0), None);
}

#[test]
fn the_end_of_a_word_that_may_be_of_a_body_is_told_however_it_is_written() {
    for (line, expected) in [
        ("any words at all QUJD", 17..21),
        ("x-QUJD ", 2..6),
        ("aQU=\tn", 5..6),
        // The quote before it is of it, and what a string puts after it.
        (r#"x"QUJD\n\r","#, 1..12),
        (r"x'QUJD\\n';", 1..11),
        (r"QUJD\nQUJD", 5..10),
        (r"QUJD\t", 5..6),
    ] {
        assert_eq!(body_end(line.as_bytes()), Some(expected), "{line}");
    }
    for line in [
        "any words at all.",
        "",
        " ",
        "('QUJD')",
        r"\n",
        r"a \n",
        r#"a "","#,
    ] {
        assert_eq!(body_end(line.as_bytes()), None, "{line}");
    }
}
