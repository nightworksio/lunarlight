use serde_json::json;

use super::*;
use crate::{Options, parse};

fn read(text: &str) -> Held {
    parse(text, &Options::new())
        .expect("it is JSON")
        .root()
        .to_serde()
        .expect("serde_json holds it")
}

#[test]
fn a_value_is_written_as_the_same_value_read_from_text_is() {
    let text = r#"{"numbers": [333333333.5, 1E30, 4.50, 2e-3, 1e-27, -0, 12],
        "string": "\u20ac$\u000F\nA'B\"\\/", "literals": [null, true, false],
        "empty": {}, "none": []}"#;
    let document = parse(text, &Options::new()).expect("it is JSON");
    let held: Held = serde_json::from_str(text).expect("it is JSON");
    assert_eq!(
        canonical(&held, Integers::Exact),
        document
            .canonical(Integers::Exact)
            .map_err(|error| error.reason())
    );
    assert_eq!(
        canonical(&held, Integers::Exact).as_deref(),
        Ok(
            r#"{"empty":{},"literals":[null,true,false],"none":[],"numbers":[333333333.5,1e+30,4.5,0.002,1e-27,0,12],"string":"€$\u000f\nA'B\"\\/"}"#
        )
    );
}

#[test]
fn members_are_sorted_by_their_keys_utf16_code_units() {
    let value = json!({
        "\u{20ac}": "Euro Sign",
        "\r": "Carriage Return",
        "\u{fb33}": "Hebrew Letter Dalet With Dagesh",
        "1": "One",
        "\u{1f600}": "Emoji: Grinning Face",
        "\u{80}": "Control",
        "\u{f6}": "Latin Small Letter O With Diaeresis",
    });
    assert_eq!(
        canonical(&value, Integers::Exact).as_deref(),
        Ok(
            "{\"\\r\":\"Carriage Return\",\"1\":\"One\",\"\u{80}\":\"Control\",\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",\"\u{20ac}\":\"Euro Sign\",\"\u{1f600}\":\"Emoji: Grinning Face\",\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
        )
    );
}

#[test]
fn a_lone_scalar_and_nested_values_are_written_whole() {
    assert_eq!(
        canonical(&json!("a"), Integers::Exact).as_deref(),
        Ok("\"a\"")
    );
    assert_eq!(
        canonical(&json!(true), Integers::Exact).as_deref(),
        Ok("true")
    );
    assert_eq!(
        canonical(&json!([[1, [2]], {"b": {"a": []}}]), Integers::Exact).as_deref(),
        Ok(r#"[[1,[2]],{"b":{"a":[]}}]"#)
    );
}

#[test]
fn an_integer_no_double_holds_is_refused_unless_rounding_is_asked_for() {
    for value in [
        json!(9_007_199_254_740_993_u64),
        json!(-9_007_199_254_740_993_i64),
        json!({"id": [u64::MAX]}),
    ] {
        assert_eq!(canonical(&value, Integers::Exact), Err(Kind::Inexact));
    }
    assert_eq!(
        canonical(&json!(9_007_199_254_740_993_u64), Integers::Rounded).as_deref(),
        Ok("9007199254740992")
    );
    assert_eq!(
        canonical(&json!(9_007_199_254_740_992_u64), Integers::Exact).as_deref(),
        Ok("9007199254740992")
    );
}

#[test]
fn a_double_is_written_as_ecmascript_writes_it() {
    let value = json!([1.0, 0.1, 1e21, 1.5e-7, -2.5, 100.0]);
    assert_eq!(
        canonical(&value, Integers::Exact).as_deref(),
        Ok("[1,0.1,1e+21,1.5e-7,-2.5,100]")
    );
}

#[test]
fn a_value_read_here_is_handed_over_as_serde_json_reads_its_text() {
    let text = r#"{"a": [1, -2, 2.5, 1e2, "x\n", true, null], "b": {"c": {}}, "d": []}"#;
    assert_eq!(
        read(text),
        serde_json::from_str::<Held>(text).expect("it is JSON")
    );
    assert_eq!(read("\"lone\""), json!("lone"));
    assert_eq!(read("null"), Held::Null);
    assert_eq!(read("false"), json!(false));
    assert_eq!(read("[]"), json!([]));
    assert_eq!(read("{}"), json!({}));
}

#[test]
fn a_member_value_is_handed_over_on_its_own() {
    let document = parse(r#"{"a": {"b": [1, {"c": 2}]}}"#, &Options::new()).expect("it is JSON");
    let member = document
        .root()
        .get(crate::Step::Key("a"))
        .expect("it is there");
    assert_eq!(member.to_serde(), Ok(json!({"b": [1, {"c": 2}]})));
}

#[test]
fn of_a_key_written_twice_the_later_member_is_kept() {
    assert_eq!(read(r#"{"a": 1, "b": 2, "a": 3}"#), json!({"a": 3, "b": 2}));
}

#[test]
fn an_integer_past_64_bits_is_handed_over_as_a_double() {
    assert_eq!(
        read("[18446744073709551616, 9007199254740993]"),
        json!([18_446_744_073_709_551_616.0_f64, 9_007_199_254_740_993_u64])
    );
}

#[test]
fn a_number_past_the_largest_double_is_refused_where_it_is() {
    let document = parse(r#"{"a": [1, 1e400]}"#, &Options::new()).expect("it is JSON");
    let refused = document
        .root()
        .to_serde()
        .expect_err("serde_json holds no such number");
    assert_eq!((refused.reason(), refused.at()), (Kind::Overflow, 10));
}

#[test]
fn no_depth_of_nesting_overflows_the_stack() {
    let depth = 100_000;
    let text = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let options = Options::new().limits(crate::Limits::new().bytes(usize::MAX).depth(usize::MAX));
    let document = parse(&text, &options).expect("it is JSON");
    let held = document.root().to_serde().expect("serde_json holds it");
    // Written back without a call for each level, and let go of a level at
    // a time, as `serde_json` lets go of a value by calling itself.
    assert_eq!(
        canonical(&held, Integers::Exact).as_deref(),
        Ok(text.as_str())
    );
    let mut held = held;
    while let Held::Array(mut items) = held {
        held = items.pop().unwrap_or_default();
    }
}
