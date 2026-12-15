use lunarlight_testkit::Seeded;

use super::*;
use crate::{Limits, Options, Step, parse};

fn written(text: &str) -> String {
    canonical(text, Integers::Exact).expect("it has a canonical form")
}

fn canonical(text: &str, integers: Integers) -> Result<String, Error> {
    parse(text, &Options::new())
        .expect("it is JSON")
        .canonical(integers)
}

fn refused(text: &str, integers: Integers) -> (Kind, usize) {
    let error = canonical(text, integers).expect_err("it has no canonical form");
    (error.reason(), error.at())
}

#[test]
fn the_rfc_s_sample_is_written_as_the_rfc_writes_it() {
    let sample = r#"{
        "numbers": [333333333.33333329, 1E30, 4.50, 2e-3, 0.000000000000000000000000001],
        "string": "\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/",
        "literals": [null, true, false]
    }"#;
    assert_eq!(
        written(sample),
        r#"{"literals":[null,true,false],"numbers":[333333333.3333333,1e+30,4.5,0.002,1e-27],"string":"€$\u000f\nA'B\"\\\\\"/"}"#
    );
}

#[test]
fn members_are_sorted_by_their_keys_utf16_code_units_as_the_rfc_sorts_them() {
    let sample = r#"{
        "\u20ac": "Euro Sign",
        "\r": "Carriage Return",
        "\ufb33": "Hebrew Letter Dalet With Dagesh",
        "1": "One",
        "\ud83d\ude00": "Emoji: Grinning Face",
        "\u0080": "Control",
        "\u00f6": "Latin Small Letter O With Diaeresis"
    }"#;
    assert_eq!(
        written(sample),
        "{\"\\r\":\"Carriage Return\",\"1\":\"One\",\"\u{80}\":\"Control\",\
         \"\u{f6}\":\"Latin Small Letter O With Diaeresis\",\"\u{20ac}\":\"Euro Sign\",\
         \"\u{1f600}\":\"Emoji: Grinning Face\",\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
    );
}

#[test]
fn a_key_past_u_ffff_sorts_before_one_its_bytes_sort_before() {
    assert_eq!(
        written("{\"\u{ff61}\": 1, \"\u{10000}\": 2, \"a\": 3}"),
        "{\"a\":3,\"\u{10000}\":2,\"\u{ff61}\":1}"
    );
}

#[test]
fn every_short_escape_and_control_character_is_written_as_json_stringify_writes_it() {
    assert_eq!(
        written(r#""\b\f\n\r\t\u0001\u001f \u007f\u2028\/\u00e9""#),
        "\"\\b\\f\\n\\r\\t\\u0001\\u001f \u{7f}\u{2028}/\u{e9}\""
    );
    assert_eq!(written(r#""\"\\""#), r#""\"\\""#);
    assert_eq!(written(r#"{"\u000a": "\u000A"}"#), r#"{"\n":"\n"}"#);
}

#[test]
fn arrays_and_objects_are_written_without_space() {
    assert_eq!(
        written(" { \"b\" : [ 1 , { \"d\" : 2 , \"c\" : [ ] } ] ,\r\n\t\"a\" : { } } "),
        r#"{"a":{},"b":[1,{"c":[],"d":2}]}"#
    );
    assert_eq!(written("[[],[[]],{}]"), "[[],[[]],{}]");
    assert_eq!(written("[3, 1, 2]"), "[3,1,2]");
}

#[test]
fn a_scalar_alone_is_written_alone() {
    for (text, canonical) in [
        ("null", "null"),
        (" true ", "true"),
        ("false", "false"),
        ("\"\"", "\"\""),
        ("-0", "0"),
        ("1.0", "1"),
    ] {
        assert_eq!(written(text), canonical, "{text}");
    }
}

#[test]
fn a_member_is_written_as_if_it_were_the_whole_document() {
    let document = parse(
        r#"{"z": 1, "proof": {"b": [2.50], "a": "x"}}"#,
        &Options::new(),
    )
    .expect("it is JSON");
    let proof = document.find(&[Step::Key("proof")]).expect("it is there");
    assert_eq!(
        proof.canonical(Integers::Exact),
        Ok(r#"{"a":"x","b":[2.5]}"#.to_owned())
    );
    let number = document.find(&[Step::Key("z")]).expect("it is there");
    assert_eq!(number.canonical(Integers::Exact), Ok("1".to_owned()));
}

/// RFC 8785, appendix B: each double by its bits, and what it is written
/// as.
#[test]
fn the_rfc_s_numbers_are_written_as_the_rfc_writes_them() {
    for (bits, text) in [
        (0x0000_0000_0000_0000_u64, "0"),
        (0x8000_0000_0000_0000, "0"),
        (0x0000_0000_0000_0001, "5e-324"),
        (0x8000_0000_0000_0001, "-5e-324"),
        (0x7fef_ffff_ffff_ffff, "1.7976931348623157e+308"),
        (0xffef_ffff_ffff_ffff, "-1.7976931348623157e+308"),
        (0x4340_0000_0000_0000, "9007199254740992"),
        (0xc340_0000_0000_0000, "-9007199254740992"),
        (0x4430_0000_0000_0000, "295147905179352830000"),
        (0x44b5_2d02_c7e1_4af5, "9.999999999999997e+22"),
        (0x44b5_2d02_c7e1_4af6, "1e+23"),
        (0x44b5_2d02_c7e1_4af7, "1.0000000000000001e+23"),
        (0x444b_1ae4_d6e2_ef4e, "999999999999999700000"),
        (0x444b_1ae4_d6e2_ef4f, "999999999999999900000"),
        (0x444b_1ae4_d6e2_ef50, "1e+21"),
        (0x3eb0_c6f7_a0b5_ed8c, "9.999999999999997e-7"),
        (0x3eb0_c6f7_a0b5_ed8d, "0.000001"),
        (0x41b3_de43_5555_5553, "333333333.3333332"),
        (0x41b3_de43_5555_5554, "333333333.33333325"),
        (0x41b3_de43_5555_5555, "333333333.3333333"),
        (0x41b3_de43_5555_5556, "333333333.3333334"),
        (0x41b3_de43_5555_5557, "333333333.33333343"),
        (0xbecb_f647_612f_3696, "-0.0000033333333333333333"),
        (0x4314_3ff3_c1cb_0959, "1424953923781206.2"),
    ] {
        let value = f64::from_bits(bits);
        assert_eq!(Double::of(value).text(), text, "{bits:016x}");
        assert_eq!(written(&format!("{value:e}")), text, "{bits:016x}");
    }
}

#[test]
fn doubles_are_written_as_ecmascript_writes_them() {
    for (value, text) in [
        (1e20, "100000000000000000000"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (0.1 + 0.2, "0.30000000000000004"),
        (-4.5, "-4.5"),
        (123.0, "123"),
        (1e30, "1e+30"),
        (1.25e30, "1.25e+30"),
        (0.5, "0.5"),
        (12.5, "12.5"),
        (1e-6, "0.000001"),
        (1.5e-6, "0.0000015"),
        (1e21, "1e+21"),
        (1.5e21, "1.5e+21"),
        (1.5e20, "150000000000000000000"),
    ] {
        assert_eq!(Double::of(value).text(), text, "{value:e}");
    }
}

#[test]
fn a_number_s_spelling_is_not_kept() {
    for (text, canonical) in [
        ("1E2", "100"),
        ("1e+2", "100"),
        ("100e-2", "1"),
        ("-0.0", "0"),
        ("0.10", "0.1"),
        ("1e-400", "0"),
        ("-1e-400", "0"),
    ] {
        assert_eq!(written(text), canonical, "{text}");
    }
}

#[test]
fn a_number_past_the_largest_double_has_no_canonical_form() {
    for integers in [Integers::Exact, Integers::Rounded] {
        assert_eq!(refused("1e400", integers), (Kind::Overflow, 0));
        assert_eq!(refused("[0, -1e400]", integers), (Kind::Overflow, 4));
        assert_eq!(
            refused(&format!("1{}", "0".repeat(309)), integers),
            (Kind::Overflow, 0)
        );
    }
}

#[test]
fn integers_are_written_as_ecmascript_writes_their_double() {
    for text in [
        "0",
        "-7",
        "9007199254740992",
        "-9007199254740992",
        "9007199254740994",
        "36028797018963964",
        "1152921504606847000",
        "48857828921783340",
        "-18014398509481984",
        "999999999999999900000",
    ] {
        assert_eq!(written(text), text);
    }
    for (text, canonical) in [
        ("1000000000000000000000", "1e+21"),
        ("100000000000000000000000", "1e+23"),
        ("-120000000000000000000000", "-1.2e+23"),
    ] {
        assert_eq!(written(text), canonical, "{text}");
    }
}

#[test]
fn an_integer_its_double_writes_otherwise_has_no_canonical_form_unless_rounded() {
    for (text, at, rounded) in [
        ("9007199254740993", 0, "9007199254740992"),
        ("-9007199254740993", 0, "-9007199254740992"),
        (
            r#"[{"a": 18446744073709551615}]"#,
            7,
            r#"[{"a":18446744073709552000}]"#,
        ),
        ("36028797018963966", 0, "36028797018963970"),
        ("1152921504606846976", 0, "1152921504606847000"),
        ("99999999999999999", 0, "100000000000000000"),
        ("123456789012345678901234", 0, "1.2345678901234569e+23"),
    ] {
        assert_eq!(
            refused(text, Integers::Exact),
            (Kind::Inexact, at),
            "{text}"
        );
        assert_eq!(canonical(text, Integers::Rounded), Ok(rounded.to_owned()));
    }
}

#[test]
fn a_fraction_or_an_exponent_is_read_as_a_double_whatever_is_asked() {
    for text in [
        "9007199254740993.0",
        "9007199254740993e0",
        "9007199254740993E0",
    ] {
        assert_eq!(written(text), "9007199254740992", "{text}");
    }
}

#[test]
fn integers_are_exact_unless_asked_otherwise() {
    assert_eq!(Integers::default(), Integers::Exact);
}

#[test]
fn an_object_with_a_key_twice_has_no_canonical_form() {
    for integers in [Integers::Exact, Integers::Rounded] {
        assert_eq!(
            refused(r#"{"b": 1, "a": 2, "\u0062": 3}"#, integers),
            (Kind::Repeated, 17)
        );
        assert_eq!(
            refused(r#"[{"a": 1}, {"c": {"a": 1, "a": 1}}]"#, integers),
            (Kind::Repeated, 26)
        );
    }
    let document = parse(r#"{"a": 1, "a": 2, "b": {"c": 3}}"#, &Options::new()).expect("JSON");
    let unrepeated = document.find(&[Step::Key("b")]).expect("it is there");
    assert_eq!(
        unrepeated.canonical(Integers::Exact),
        Ok(r#"{"c":3}"#.to_owned())
    );
}

#[test]
fn an_error_names_its_line() {
    let error = canonical("[\n1,\n1e999]", Integers::Exact).expect_err("overflow");
    assert_eq!(error.line(), 3);
    assert_eq!(
        error.to_string(),
        "line 3: a number is past the largest double"
    );
}

#[test]
fn a_tree_deeper_than_the_stack_is_written_without_a_call_for_each_level() {
    let depth = 200_000;
    let text = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let options = Options::new().limits(Limits::default().bytes(text.len()).depth(depth));
    let document = parse(&text, &options).expect("it is JSON");
    assert_eq!(document.canonical(Integers::Exact), Ok(text));
    let keyed = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
    let options = Options::new().limits(Limits::default().bytes(keyed.len()).depth(depth));
    let document = parse(&keyed, &options).expect("it is JSON");
    assert_eq!(document.canonical(Integers::Exact), Ok(keyed));
}

/// A JSON string drawn from `draw`, which is the same on every run, so a
/// case that fails fails again, quoted onto `out`.
fn drawn_string(draw: &mut Seeded, out: &mut String) {
    let mut text = String::new();
    for _ in 0..draw.below(6) {
        let character = match draw.below(4) {
            0 => char::from_u32(u32::try_from(draw.below(0x80)).unwrap()),
            1 => char::from_u32(u32::try_from(draw.below(0x800)).unwrap()),
            2 => char::from_u32(u32::try_from(draw.below(0x11_0000)).unwrap()),
            _ => Some(['"', '\\', '\u{1f}', '\u{2028}'][draw.below(4)]),
        };
        text.extend(character);
    }
    quote(out, &text);
}

/// A JSON value drawn as [`drawn_string`] draws, nested at most `depth`
/// deep, written onto `out` with spaces its canonical form leaves out.
fn drawn_value(draw: &mut Seeded, out: &mut String, depth: u32) {
    let pick = if depth == 0 {
        draw.below(5)
    } else {
        draw.below(7)
    };
    match pick {
        0 => out.push_str(["null", "true", "false"][draw.below(3)]),
        1 => {
            let integer = i64::try_from(draw.number().checked_rem(1 << 54).unwrap())
                .unwrap()
                .checked_sub(1 << 53)
                .unwrap();
            out.push_str(&integer.to_string());
        }
        2 => {
            let double = f64::from_bits(draw.number());
            if double.is_finite() {
                let _ = write!(out, "{double:e}");
            } else {
                out.push_str("0.5");
            }
        }
        3 | 4 => drawn_string(draw, out),
        5 => {
            out.push('[');
            for at in 0..draw.below(4) {
                if at > 0 {
                    out.push_str(" , ");
                }
                drawn_value(draw, out, depth.saturating_sub(1));
            }
            out.push(']');
        }
        _ => {
            out.push('{');
            for at in 0..draw.below(4) {
                if at > 0 {
                    out.push(',');
                }
                let _ = write!(out, "\"{at}");
                let mut key = String::new();
                drawn_string(draw, &mut key);
                out.push_str(key.strip_prefix('"').unwrap_or(&key));
                out.push_str(" :\n");
                drawn_value(draw, out, depth.saturating_sub(1));
            }
            out.push('}');
        }
    }
}

#[test]
fn a_canonical_text_is_its_own_canonical_form() {
    let mut draw = Seeded::new(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2000 {
        let mut text = String::new();
        drawn_value(&mut draw, &mut text, 3);
        let once = written(&text);
        assert_eq!(written(&once), once, "{text}");
    }
}

#[test]
fn a_double_halfway_between_two_shortest_decimals_is_written_with_the_even_one() {
    let [whole, quarter, _, three_quarters] = [0x4314_3ff3_c1cb_0958_u64, 0x0959, 0x095a, 0x095b]
        .map(|bits| f64::from_bits(bits | 0x4314_3ff3_c1cb_0000));
    assert_eq!(Double::of(quarter).text(), "1424953923781206.2");
    assert_eq!(Double::of(-quarter).text(), "-1424953923781206.2");
    assert_eq!(Double::of(three_quarters).text(), "1424953923781206.8");
    for (odd, even) in [
        ("14249539237812067", "14249539237812068"),
        ("14249539237812063", "14249539237812062"),
    ] {
        let mut double = Double {
            negative: false,
            digits: odd.to_owned(),
            point: 16,
        };
        let halfway = if odd.ends_with('7') {
            three_quarters
        } else {
            quarter
        };
        double.break_tie(halfway);
        assert_eq!(double.digits, even);
    }
    let mut unmoved = Double {
        negative: false,
        digits: "14249539237812061".to_owned(),
        point: 16,
    };
    unmoved.break_tie(whole);
    assert_eq!(unmoved.digits, "14249539237812061");
    let mut empty = Double {
        negative: false,
        digits: String::new(),
        point: 1,
    };
    empty.break_tie(0.0);
    assert_eq!(empty.digits, "");
}

#[test]
fn a_string_is_quoted_as_json_stringify_writes_it() {
    assert_eq!(
        crate::quoted("\u{8}\u{c}\n\r\t\u{0}\u{1}\u{1f} \u{7f}\u{2028}/\u{e9}\"\\"),
        "\"\\b\\f\\n\\r\\t\\u0000\\u0001\\u001f \u{7f}\u{2028}/\u{e9}\\\"\\\\\""
    );
    assert_eq!(crate::quoted(""), "\"\"");
    let mut out = String::from("x:");
    crate::quote_into(&mut out, "y");
    assert_eq!(out, "x:\"y\"");
}

#[test]
fn a_double_is_written_as_ecmascript_writes_it_and_none_is_no_number() {
    let cases = [
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-2.5, "-2.5"),
        (0.1, "0.1"),
        (123_456_789_012_345_680_000.0, "123456789012345680000"),
        (1e21, "1e+21"),
        (0.000_001, "0.000001"),
        (1.5e-7, "1.5e-7"),
        (f64::MAX, "1.7976931348623157e+308"),
        (1_424_953_923_781_206.2, "1424953923781206.2"),
    ];
    for (value, written) in cases {
        assert_eq!(crate::number(value).as_deref(), Some(written), "{value:e}");
    }
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(crate::number(value), None);
    }
}
