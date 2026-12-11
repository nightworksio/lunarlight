use super::*;

/// The string at the start of `text`: where it ends and what it says, and
/// what it shows of the document's style.
fn read(text: &str) -> (Result<(usize, Said<'_>), Wrong>, Marks) {
    let mut marks = Marks::default();
    let read = string(text, 0, &mut marks);
    (read, marks)
}

fn said(text: &str) -> (usize, String) {
    let (read, _) = read(text);
    let (end, said) = read.expect("it is a string");
    (end, (*said).to_owned())
}

#[test]
fn a_string_without_an_escape_is_borrowed_from_the_text() {
    let (read, marks) = read("\"a b\" ,");
    let (end, said) = read.expect("it is a string");
    assert_eq!(end, 5);
    assert!(matches!(said, Said::Written("a b")));
    assert_eq!(marks, Marks::default());
    let (end, said) = string("[\"\"]", 1, &mut Marks::default()).expect("it is a string");
    assert!(end == 3 && matches!(said, Said::Written("")));
}

#[test]
fn each_escape_reads_as_the_character_it_stands_for() {
    assert_eq!(
        said(r#""a\"\\\/\b\f\n\r\tz""#),
        (20, "a\"\\/\u{8}\u{c}\n\r\tz".to_owned())
    );
    assert_eq!(said(r#""\u00e9\u20AC""#), (14, "é€".to_owned()));
    assert_eq!(said(r#""x\ud83d\ude00y""#), (16, "x😀y".to_owned()));
    assert_eq!(said(r#""\u0000""#), (8, "\0".to_owned()));
    let (read, _) = read(r#""a\nb""#);
    assert!(matches!(read, Ok((_, Said::Built(_)))));
}

#[test]
fn a_string_with_an_escape_is_built_in_room_for_all_it_is_written_in() {
    // What is built is wiped when it is let go of; room it outgrew would
    // be let go of unwiped, so it is never outgrown.
    for (text, written) in [
        (r#""a\nb""#, 4),
        (r#""\"\"\"""#, 6),
        (r#""x\\\"y\u00e9\ud83d\ude00z" , "#, 25),
        ("\"\\u20ac\"", 6),
    ] {
        let (read, _) = read(text);
        let Ok((_, Said::Built(built))) = read else {
            panic!("{text:?} is built");
        };
        assert!(built.len() <= written, "{text:?}");
        assert_eq!(built.capacity(), written, "{text:?}");
    }
    // A string that does not close is given the rest of the text.
    assert_eq!(closing(br#"ab\"c"#, 0), 5);
    assert_eq!(closing(br"ab\", 0), 3);
    assert_eq!(closing(br#"ab"c"#, 1), 2);
}

#[test]
fn what_a_string_shows_of_the_style_is_marked() {
    let (_, marks) = read("\"é/<\"");
    let mut expected = Marks::default();
    for byte in "é/<".bytes() {
        expected.raw(byte);
    }
    assert_eq!(marks, expected);

    let (_, marks) = read(r#""\/\u00E9\u003c\n""#);
    let mut expected = Marks::default();
    expected.escaped('/', true);
    for digit in *b"00E9003c" {
        expected.hex(digit);
    }
    expected.escaped('é', false);
    expected.escaped('<', false);
    assert_eq!(marks, expected);
    assert_ne!(marks, Marks::default());
}

#[test]
fn a_string_that_is_not_json_is_refused_where_it_goes_wrong() {
    for (text, wrong) in [
        ("\"abc", (Kind::End, 4)),
        ("\"a\\", (Kind::End, 3)),
        ("\"a\\x\"", (Kind::Escape, 2)),
        ("\"a\\'\"", (Kind::Escape, 2)),
        ("\"\\u12G4\"", (Kind::Escape, 1)),
        ("\"\\u12", (Kind::End, 5)),
        ("\"\\ud800\"", (Kind::Surrogate, 1)),
        ("\"\\ud800\\n\"", (Kind::Surrogate, 1)),
        ("\"\\ud800\\u0041\"", (Kind::Surrogate, 1)),
        ("\"\\ud800\\ud800\"", (Kind::Surrogate, 1)),
        ("\"\\udbff\\ue000\"", (Kind::Surrogate, 1)),
        ("\"\\ud800\\uZZZZ\"", (Kind::Escape, 7)),
        ("\"\\udc00\"", (Kind::Surrogate, 1)),
        ("\"\\udfff\"", (Kind::Surrogate, 1)),
        ("\"a\nb\"", (Kind::Control, 2)),
        ("\"\u{1f}\"", (Kind::Control, 1)),
        ("\"\0\"", (Kind::Control, 1)),
    ] {
        let (read, _) = read(text);
        assert_eq!(read.map(|_| ()), Err(wrong), "{text:?}");
    }
    // The halves at the edges of their ranges are a character.
    assert_eq!(said(r#""\ud800\udc00""#).1, "\u{10000}");
    assert_eq!(said(r#""\udbff\udfff""#).1, "\u{10ffff}");
    assert_eq!(said(r#""\ud7ff\ue000""#).1, "\u{d7ff}\u{e000}");
    // DEL and what is beyond ASCII need no escape.
    assert_eq!(said("\"\u{7f}\u{80}\"").1, "\u{7f}\u{80}");
}

#[test]
fn a_number_ends_where_json_says_it_does() {
    for (text, end) in [
        ("0", 1),
        ("-0", 2),
        ("12,", 2),
        ("1.50]", 4),
        ("-1.5e+3}", 7),
        ("1E-7", 4),
        ("1e7 ", 3),
        ("0x", 1),
        ("10", 2),
        ("9", 1),
        ("1.0e0", 5),
    ] {
        assert_eq!(number(text.as_bytes(), 0), Some(end), "{text}");
    }
    assert_eq!(number(b"[-1]", 1), Some(3));
}

#[test]
fn a_number_not_written_as_json_writes_one_has_no_end() {
    for text in [
        "", "-", "-a", "+1", ".5", "01", "-01", "00", "1.", "1.e5", "1e", "1e+", "1E-", "a",
    ] {
        assert_eq!(number(text.as_bytes(), 0), None, "{text}");
    }
}

#[test]
fn a_number_is_one_only_where_it_is_the_whole_text() {
    assert!(is_number("-12.5e3"));
    assert!(!is_number("12 "));
    assert!(!is_number(" 12"));
    assert!(!is_number(""));
}

#[test]
fn digits_are_counted_from_where_they_start() {
    assert_eq!(digits(b"a123b", 1), 4);
    assert_eq!(digits(b"a123b", 0), 0);
    assert_eq!(digits(b"12", 5), 5);
    assert_eq!(some_digits(b"a1", 1), Some(2));
    assert_eq!(some_digits(b"a1", 0), None);
}
