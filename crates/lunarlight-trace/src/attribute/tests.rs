use lunarlight_secret::REDACTED;

use super::*;
use crate::testing::Rules;

/// A redactor of the rules a redactor ships with.
fn shipped() -> Rules {
    Rules::shipped()
}

/// `value` set as `key`, through a redactor of the rules that ship, its
/// texts kept to 64 bytes.
fn set(key: &str, value: impl Into<Value>) -> Value {
    Attribute::scrubbed(&shipped(), key, value, 64).value
}

#[test]
fn a_value_no_rule_takes_is_kept_as_it_was_given() {
    assert_eq!(set("note.id", "7"), Value::Text("7".to_owned()));
    assert_eq!(set("note.read", true), Value::Bool(true));
    assert_eq!(set("note.size", 12_i64), Value::Int(12));
    assert_eq!(set("http.response.status_code", 200_u16), Value::Int(200));
    assert_eq!(set("note.weight", 0.5), Value::Double(0.5));
    assert!(matches!(set("note.weight", f64::NAN), Value::Double(nan) if nan.is_nan()));
    assert_eq!(
        set("note.weight", f64::INFINITY),
        Value::Double(f64::INFINITY)
    );
    assert_eq!(
        set("note.title", String::from("Milk")),
        Value::Text("Milk".to_owned())
    );
}

#[test]
fn a_credential_s_key_takes_its_value_whole_whatever_its_kind() {
    let marker = Value::Text(REDACTED.to_owned());
    assert_eq!(set("password", "swordfish"), marker);
    assert_eq!(set("password", 1234_i64), marker);
    assert_eq!(set("api_key", f64::NEG_INFINITY), marker);
    assert_eq!(set("token", false), marker);
}

#[test]
fn a_known_secret_is_taken_out_of_any_text() {
    let redactor = Rules::knowing("s3cr3t-value");
    let kept = Attribute::scrubbed(&redactor, "note.title", "a s3cr3t-value b", 64);
    assert_eq!(kept.key(), "note.title");
    assert_eq!(kept.value(), &Value::Text(format!("a {REDACTED} b")));
    assert_eq!(
        scrubbed_text(&redactor, "GET s3cr3t-value", 64),
        format!("GET {REDACTED}")
    );
    assert_eq!(format!("{kept:?}"), "note.title: Text");
    let boxed: Box<dyn Scrub> = Box::new(redactor);
    let shared = Arc::new(Rules::knowing("s3cr3t-value"));
    for scrub in [&boxed as &dyn Scrub, &shared, &&shared] {
        assert_eq!(scrub.text("s3cr3t-value"), REDACTED);
        let mut value = Json::String("s3cr3t-value".to_owned());
        scrub.value(&mut value);
        assert_eq!(value, REDACTED);
    }
}

#[test]
fn a_text_is_cut_at_the_edge_of_a_character() {
    assert_eq!(
        set("note.title", "a".repeat(70)),
        Value::Text("a".repeat(64))
    );
    let kept = Attribute::scrubbed(&shipped(), "t", "aé", 2);
    assert_eq!(kept.value, Value::Text("a".to_owned()));
    assert_eq!(scrubbed_text(&shipped(), "abc", 2), "ab");
    assert_eq!(set("note.size", 1_i64), Value::Int(1));
}

#[test]
fn a_value_shows_its_kind_alone() {
    let shown: Vec<String> = [
        Value::from("hunter2"),
        Value::from(true),
        Value::from(1_i64),
        Value::from(1.5),
    ]
    .iter()
    .map(|value| format!("{value:?}"))
    .collect();
    assert_eq!(shown, ["Text", "Bool", "Int", "Double"]);
    assert_eq!(unfinite(f64::NAN), "NaN");
    assert_eq!(unfinite(f64::INFINITY), "Infinity");
    assert_eq!(unfinite(f64::NEG_INFINITY), "-Infinity");
}

#[test]
fn attributes_past_the_most_are_counted_and_a_key_set_again_keeps_its_last_value() {
    let told = [
        ("a".to_owned(), Value::from(1_i64)),
        ("b".to_owned(), Value::from(2_i64)),
        ("a".to_owned(), Value::from(3_i64)),
        ("c".to_owned(), Value::from(4_i64)),
        ("d".to_owned(), Value::from(5_i64)),
    ];
    let (kept, dropped) = scrubbed_all(&shipped(), told, 2, 64);
    let kept: Vec<(&str, &Value)> = kept.iter().map(|kept| (kept.key(), kept.value())).collect();
    assert_eq!(kept, [("a", &Value::Int(3)), ("b", &Value::Int(2))]);
    assert_eq!(dropped, 2);
}

#[test]
fn a_value_is_text_as_json_writes_it_and_proto3_names_a_double_that_is_no_number() {
    let texts = [
        (Value::from("a b"), "a b"),
        (Value::from(true), "true"),
        (Value::from(false), "false"),
        (Value::from(-7_i64), "-7"),
        (Value::from(1.5), "1.5"),
        (Value::from(f64::NAN), "NaN"),
        (Value::from(f64::INFINITY), "Infinity"),
        (Value::from(f64::NEG_INFINITY), "-Infinity"),
    ];
    for (value, text) in texts {
        assert_eq!(value.text(), text, "{value:?}");
    }
}

#[test]
fn a_list_is_kept_as_the_redactor_leaves_each_of_its_values() {
    let texts = |texts: &[&str]| {
        Value::from(
            texts
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<String>>(),
        )
    };
    assert_eq!(set("note.tags", texts(&["a", "b"])), texts(&["a", "b"]));
    assert_eq!(
        set("note.links", texts(&["a", "password=swordfish"])),
        texts(&["a", &format!("password={REDACTED}")])
    );
    assert_eq!(
        set("note.sizes", vec![1_i64, 2]),
        Value::List(List::Int(vec![1, 2]))
    );
    assert_eq!(
        set("note.read", vec![true]),
        Value::List(List::Bool(vec![true]))
    );
    assert_eq!(
        set("note.weights", List::Double(vec![0.5])),
        Value::from(vec![0.5])
    );
    // A credential's key takes the list whole, whatever it holds.
    let marker = Value::Text(REDACTED.to_owned());
    assert_eq!(set("token", vec![1_i64]), marker);
    assert_eq!(set("password", texts(&["a"])), marker);
}

#[test]
fn a_list_is_cut_to_the_values_that_fit_whole() {
    let cut = |value: Value, most: usize| Attribute::scrubbed(&shipped(), "k", value, most).value;
    let texts = |texts: &[&str]| -> Value {
        let texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
        texts.into()
    };
    // Each text takes its bytes and one more, so two of one byte take four.
    assert_eq!(cut(texts(&["a", "b", "c"]), 5), texts(&["a", "b"]));
    assert_eq!(cut(texts(&["a", "b"]), 4), texts(&["a", "b"]));
    assert_eq!(cut(texts(&["a", "b"]), 3), texts(&["a"]));
    assert_eq!(cut(texts(&["", "", ""]), 2), texts(&["", ""]));
    // What comes after one that does not fit is left out with it.
    assert_eq!(cut(texts(&["abcd", ""]), 4), texts(&[]));
    // Any other value takes eight.
    assert_eq!(cut(vec![1_i64, 2, 3].into(), 23), vec![1_i64, 2].into());
    assert_eq!(cut(vec![1_i64, 2].into(), 16), vec![1_i64, 2].into());
    assert_eq!(cut(vec![true, false].into(), 8), vec![true].into());
    assert_eq!(cut(vec![0.5, 1.5].into(), 15), vec![0.5].into());
}

#[test]
fn a_list_is_text_as_a_json_array_and_shows_its_kind_and_its_length() {
    let texts = Value::from(vec!["a \"b\"".to_owned(), "c".to_owned()]);
    assert_eq!(texts.text(), r#"["a \"b\"","c"]"#);
    assert_eq!(Value::from(vec![1_i64, -2]).text(), "[1,-2]");
    assert_eq!(Value::from(vec![true, false]).text(), "[true,false]");
    assert_eq!(
        Value::from(vec![0.5, f64::NAN, f64::NEG_INFINITY]).text(),
        r#"[0.5,"NaN","-Infinity"]"#
    );
    assert_eq!(Value::from(Vec::<i64>::new()).text(), "[]");
    assert_eq!(format!("{texts:?}"), "List");
    let shown: Vec<String> = [
        List::Text(vec!["hunter2".to_owned()]),
        List::Bool(vec![true, false]),
        List::Int(Vec::new()),
        List::Double(vec![0.5]),
    ]
    .iter()
    .map(|list| format!("{list:?}"))
    .collect();
    assert_eq!(shown, ["Text[1]", "Bool[2]", "Int[0]", "Double[1]"]);
}

#[test]
fn a_value_says_whether_it_is_kept_whole_and_is_cut_alike() {
    let texts = || Value::from(vec!["a".to_owned(), "b".to_owned()]);
    for (value, whole) in [
        (Value::from("aé"), 3),
        (texts(), 4),
        (Value::from(vec![1_i64, 2]), 16),
    ] {
        assert!(value.fits(whole), "{value:?}");
        assert!(!value.fits(whole.saturating_sub(1)), "{value:?}");
        assert_eq!(value.clone().cut(whole), value);
    }
    assert_eq!(Value::from("aé").cut(2), Value::from("a"));
    assert_eq!(texts().cut(3), Value::from(vec!["a".to_owned()]));
    for value in [Value::from(7_i64), Value::from(true), Value::from(0.5)] {
        assert!(value.fits(0), "{value:?}");
        assert_eq!(value.clone().cut(0), value);
    }
}

#[test]
fn a_value_is_written_as_json_with_its_text_quoted() {
    assert_eq!(Value::from("a\"b\n").json(), r#""a\"b\n""#);
    assert_eq!(Value::from(f64::NAN).json(), r#""NaN""#);
    assert_eq!(Value::from(2.0).json(), "2");
    assert_eq!(Value::from(true).json(), "true");
    assert_eq!(Value::from(vec!["a".to_owned()]).json(), r#"["a"]"#);
}

#[test]
fn a_whole_number_of_32_bits_or_fewer_is_held_as_it_is() {
    assert_eq!(Value::from(-7_i32), Value::Int(-7));
    assert_eq!(Value::from(u32::MAX), Value::Int(4_294_967_295));
}

#[test]
fn what_an_error_said_is_told_by_its_fields() {
    use lunarlight_said::{Said, Whole};

    let said = Said::new("acme.name.too_long")
        .public("most", Whole::from(8_u8))
        .public("names", lunarlight_said::List::of(&["ada"][..]))
        .private("name", "s3cret");
    let told: Vec<(String, Value)> = said
        .fields()
        .into_iter()
        .map(|(key, field)| (key, Value::from(field)))
        .collect();
    assert_eq!(
        told,
        [
            (
                "message.id".to_owned(),
                Value::Text("acme.name.too_long".to_owned())
            ),
            ("message.arguments.most".to_owned(), Value::Int(8)),
            (
                "message.arguments.names".to_owned(),
                Value::List(List::Text(vec!["ada".to_owned()]))
            ),
        ]
    );
    assert_eq!(
        set(
            "message.id",
            lunarlight_said::Field::Text("acme.id".to_owned())
        ),
        Value::Text("acme.id".to_owned())
    );
}
