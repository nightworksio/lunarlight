use super::*;
use crate::testing::joined;

fn read(line: &str, before: usize) -> Line {
    Lines::new().unwrap().read(line.as_bytes(), before)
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
    let opened = |line: &str, range| lines.opened(joined(line).as_bytes(), &range);
    let line = "12:00 web -----BEGIN PRIV<>ATE KEY-----";
    let end = joined(line).len();
    assert_eq!(opened(line, 10..end), Some(2));
    assert_eq!(opened(line, 10..end - 1), None);
    let line = "-----BEGIN PRIV<>ATE KEY-----QUJD-----END PRIV<>ATE KEY-----";
    assert_eq!(opened(line, 0..joined(line).len()), None);
}
