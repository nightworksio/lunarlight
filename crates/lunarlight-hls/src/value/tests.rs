use super::*;

fn value(written: &str) -> Value {
    Value::new(written).unwrap()
}

#[test]
fn a_value_is_quoted_or_has_no_quote_comma_or_space() {
    assert_eq!(value("\"a, b\"").as_quoted(), Some("a, b"));
    assert_eq!(value("\"\"").as_quoted(), Some(""));
    assert_eq!(value("VOD").as_enumerated(), Some("VOD"));
    for refused in [
        "", "\"", "\"a", "a\"", "\"a\"b\"", "a,b", "a b", "a\tb", "\"a\nb\"", "\"a\rb\"", "a\r",
    ] {
        assert_eq!(Value::new(refused), None, "{refused:?}");
    }
}

#[test]
fn a_value_is_written_as_it_was() {
    assert_eq!(value("\"x\"").written(), "\"x\"");
    assert_eq!(value("x").written(), "x");
    assert_eq!(value("\"x\"").text(), "x");
    assert!(value("\"x\"").is_quoted());
    assert!(!value("x").is_quoted());
}

#[test]
fn a_quoted_value_is_no_other_type() {
    let quoted = value("\"12\"");
    assert_eq!(quoted.as_enumerated(), None);
    assert_eq!(quoted.as_integer(), None);
    assert_eq!(quoted.as_hex(), None);
    assert_eq!(quoted.as_float(), None);
    assert_eq!(quoted.as_signed_float(), None);
    assert_eq!(quoted.as_resolution(), None);
    assert_eq!(value("12").as_quoted(), None);
    assert_eq!(value("12").as_list(), None);
}

#[test]
fn an_integer_is_up_to_twenty_digits_within_sixty_four_bits() {
    assert_eq!(value("0").as_integer(), Some(0));
    assert_eq!(value("007").as_integer(), Some(7));
    assert_eq!(value("18446744073709551615").as_integer(), Some(u64::MAX));
    assert_eq!(value("18446744073709551616").as_integer(), None);
    assert_eq!(value("000000000000000000001").as_integer(), None);
    assert_eq!(value("+1").as_integer(), None);
    assert_eq!(value("1.0").as_integer(), None);
}

#[test]
fn a_hexadecimal_sequence_is_read_in_either_case() {
    assert_eq!(value("0x1A2b").as_hex(), Some("1A2b"));
    assert_eq!(value("0X00").as_hex(), Some("00"));
    assert_eq!(value("0x").as_hex(), None);
    assert_eq!(value("1A").as_hex(), None);
    assert_eq!(value("0xG1").as_hex(), None);
    assert_eq!(value("0x1A2b").as_hex_bytes(), Some(vec![0x1a, 0x2b]));
    assert_eq!(value("0xabc").as_hex_bytes(), Some(vec![0x0a, 0xbc]));
    assert_eq!(value("0xF").as_hex_bytes(), Some(vec![0x0f]));
    assert_eq!(value("0x9").as_hex_bytes(), Some(vec![0x09]));
    assert_eq!(value("x").as_hex_bytes(), None);
}

#[test]
fn a_float_is_digits_with_at_most_one_point() {
    assert_eq!(value("6.006").as_float(), Some(6.006));
    assert_eq!(value("6").as_float(), Some(6.0));
    assert_eq!(value("6.").as_float(), Some(6.0));
    assert_eq!(value(".5").as_float(), Some(0.5));
    for refused in [".", "1.2.3", "-1", "1e3", "1_0", "a"] {
        assert_eq!(value(refused).as_float(), None, "{refused}");
    }
    assert_eq!(float(""), None);
    assert_eq!(value("-2.5").as_signed_float(), Some(-2.5));
    assert_eq!(value("2.5").as_signed_float(), Some(2.5));
    assert_eq!(value("--1").as_signed_float(), None);
    assert_eq!(value("-").as_signed_float(), None);
}

#[test]
fn a_resolution_is_two_integers_parted_by_a_small_x() {
    assert_eq!(value("416x234").as_resolution(), Some((416, 234)));
    for refused in ["416X234", "416x", "x234", "416x234x1", "4.1x2", "416"] {
        assert_eq!(value(refused).as_resolution(), None, "{refused}");
    }
}

#[test]
fn a_list_is_the_items_of_a_quoted_string() {
    assert_eq!(
        value("\"public.accessibility.describes-video,public.easy-to-read\"").as_list(),
        Some(vec![
            "public.accessibility.describes-video",
            "public.easy-to-read"
        ])
    );
}

#[test]
fn a_value_never_shows_what_it_says() {
    let shown = format!("{:?}", value("\"https://a.example/k?token=hush\""));
    assert_eq!(shown, "Value { quoted: true, len: 30 }");
}

#[test]
fn a_nibble_is_one_digit_s_worth() {
    assert_eq!(nibble(b'0'), Some(0));
    assert_eq!(nibble(b'9'), Some(9));
    assert_eq!(nibble(b'a'), Some(10));
    assert_eq!(nibble(b'F'), Some(15));
    assert_eq!(nibble(b'g'), None);
}
