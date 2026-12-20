use super::*;

/// What `text` is, where it is no integer too large.
fn is(text: &str) -> Plain {
    plain(text).expect("it is read")
}

#[test]
fn the_nulls_are_the_five_spellings_of_the_core_schema() {
    for text in ["", "~", "null", "Null", "NULL"] {
        assert_eq!(is(text), Plain::Null, "{text}");
    }
    for text in ["nULL", "nil", "none", "None", "~~", "null ", "Nul"] {
        assert_eq!(is(text), Plain::Text, "{text}");
    }
}

#[test]
fn the_booleans_are_true_and_false_in_three_cases_and_nothing_else() {
    for text in ["true", "True", "TRUE"] {
        assert_eq!(is(text), Plain::Bool(true), "{text}");
    }
    for text in ["false", "False", "FALSE"] {
        assert_eq!(is(text), Plain::Bool(false), "{text}");
    }
    // What YAML 1.1 read as booleans, and the core schema reads as text.
    for text in [
        "yes", "Yes", "YES", "no", "No", "NO", "on", "On", "ON", "off", "Off", "OFF", "y", "Y",
        "n", "N", "tRUE", "fALSE", "truE",
    ] {
        assert_eq!(is(text), Plain::Text, "{text}");
    }
}

#[test]
fn an_integer_is_decimal_octal_or_hexadecimal() {
    let integers = [
        ("0", 0),
        ("7", 7),
        ("-7", -7),
        ("+7", 7),
        ("-0", 0),
        ("017", 17),
        ("0o17", 15),
        ("0o0", 0),
        ("0x1f", 31),
        ("0x1F", 31),
        ("0xfF", 255),
        ("0x0", 0),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
        ("0x7fffffffffffffff", i64::MAX),
        ("0o777777777777777777777", i64::MAX),
        ("000000000000000000000000000001", 1),
    ];
    for (text, integer) in integers {
        assert_eq!(is(text), Plain::Integer(integer), "{text}");
    }
}

#[test]
fn what_yaml_1_1_read_as_a_number_and_the_core_schema_does_not_is_text() {
    for text in [
        "1_000",
        "0b101",
        "0B1",
        "0O17",
        "0X1F",
        "-0x1f",
        "+0x1f",
        "-0o17",
        "+0o17",
        "0o",
        "0x",
        "0o8",
        "0xg",
        "0o1.5",
        "1:30",
        "190:20:30",
        "1:30.5",
        "2001-12-14",
        "2001-12-14T21:59:43Z",
        "1,000",
        "１２",
        "+",
        "-",
        "++1",
        "--1",
        "+-1",
        "1+",
        "0x-1",
        "0x+1",
        "0o+7",
        "1 2",
    ] {
        assert_eq!(is(text), Plain::Text, "{text}");
    }
}

#[test]
fn an_integer_past_64_bits_is_an_overflow_and_never_another_number() {
    for text in [
        "9223372036854775808",
        "-9223372036854775809",
        "+9223372036854775808",
        "0x8000000000000000",
        "0xffffffffffffffffffff",
        "0o1000000000000000000000",
        "123456789012345678901234567890",
    ] {
        assert_eq!(plain(text), Err(Overflow), "{text}");
    }
}

#[test]
fn a_float_has_a_point_an_exponent_or_both() {
    let floats = [
        ("1.0", 1.0),
        ("1.", 1.0),
        (".5", 0.5),
        ("-.5", -0.5),
        ("+.5", 0.5),
        ("0.1", 0.1),
        ("-1.5", -1.5),
        ("+1.5", 1.5),
        ("1e3", 1000.0),
        ("1E3", 1000.0),
        ("1e+3", 1000.0),
        ("1e-3", 0.001),
        ("1.e3", 1000.0),
        (".5e1", 5.0),
        ("1.5E-1", 0.15),
        ("6.02e23", 6.02e23),
        ("0e0", 0.0),
        ("1e999", f64::INFINITY),
        ("-1e999", f64::NEG_INFINITY),
        ("1e-999", 0.0),
        ("9223372036854775808.0", 9_223_372_036_854_775_808.0),
        ("0.1e1", 1.0),
    ];
    for (text, float) in floats {
        assert_eq!(is(text), Plain::Float(float), "{text}");
    }
    let Plain::Float(zero) = is("-0.0") else {
        panic!("-0.0 is a float");
    };
    assert!(
        zero == 0.0 && zero.is_sign_negative(),
        "the sign of a zero is kept"
    );
}

#[test]
fn the_infinities_and_not_a_number_are_spelled_three_ways_each() {
    for text in [".inf", ".Inf", ".INF", "+.inf", "+.Inf", "+.INF"] {
        assert_eq!(is(text), Plain::Float(f64::INFINITY), "{text}");
    }
    for text in ["-.inf", "-.Inf", "-.INF"] {
        assert_eq!(is(text), Plain::Float(f64::NEG_INFINITY), "{text}");
    }
    for text in [".nan", ".NaN", ".NAN"] {
        let Plain::Float(float) = is(text) else {
            panic!("{text} is a float");
        };
        assert!(float.is_nan(), "{text}");
    }
    for text in [
        "inf",
        "Inf",
        "nan",
        "NaN",
        "infinity",
        "-.nan",
        "+.nan",
        ".Nan",
        ".iNF",
        ".INf",
        ".infinity",
        "-inf",
        "+inf",
        "-.Infinity",
    ] {
        assert_eq!(is(text), Plain::Text, "{text}");
    }
}

#[test]
fn what_is_nearly_a_float_is_text() {
    for text in [
        ".", "-.", "+.", ".e3", "e3", "1e", "1e+", "1e-", "1.5e", "1ee3", "1e3e4", "1.2.3", "1..2",
        "1.5.e3", "1e1.5", "1e+-3", "1e++3", "1.5f", "0x1.8", "1,5", "1. 5", "1.e", ".e", "1e 3",
        "1_0.5", "1.5_0", "٣.٥", "-e3", "+E3", "1.-5", "-.e1", "1.e+", ".5.", "1x.5",
    ] {
        assert_eq!(is(text), Plain::Text, "{text}");
    }
}

#[test]
fn the_helpers_ask_for_at_least_one_character() {
    assert!(!digits(""));
    assert!(digits("0"));
    assert!(digits("0123456789"));
    assert!(!digits("12a"));
    assert!(!all("", |_| true));
    assert!(all("ab", |letter| letter == 'a' || letter == 'b'));
    assert!(!all("ab", |letter| letter == 'a'));
    assert!(float("1.5"));
    assert!(!float(""));
}

#[test]
fn a_float_s_whole_part_and_fraction_are_each_digits() {
    // Rust would read neither as a number, but neither is a float to
    // begin with.
    assert!(!float("1x.5"));
    assert!(!float("1.x"));
}
