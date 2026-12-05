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
    let passed = |text: &str, open| lines.passed(joined(text).as_bytes(), open);
    let begin = "-----BEGIN RSA PRIV<>ATE KEY-----";
    let end = "-----END RSA PRIV<>ATE KEY-----";
    let open = Some(Open(Some(3)));
    assert_eq!(passed(&format!("x {begin} y"), None), Some(Open(None)));
    assert_eq!(passed(&format!("{begin}{end}"), open), None);
    assert_eq!(passed(&format!("{end}{begin}"), open), Some(Open(None)));
    assert_eq!(passed("-----BEGIN CERTIFICATE-----", None), None);
    assert_eq!(passed("xyz", open), open);
}

#[test]
fn the_longest_edge_is_as_long_as_an_edge_can_be() {
    let label = "A".repeat(16);
    let longest = joined(&format!("-----BEGIN {label} {label} PRIV<>ATE KEY"));
    let edge = compiled(NAME, PATTERN).unwrap();
    assert_eq!(edge.find(longest.as_bytes()).unwrap().len(), longest.len());
    assert_eq!(LONGEST_EDGE, longest.len());
    let longer = joined(&format!("-----BEGIN A{label} {label} PRIV<>ATE KEY"));
    assert!(!edge.is_match(longer.as_bytes()));
}
