//! Tests of reading through serde with an object alone for a struct.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};

use super::*;

#[derive(Debug, Deserialize, PartialEq)]
struct Named {
    name: String,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Count(u64);

#[derive(Debug, Deserialize)]
struct Holder {
    #[serde(rename = "name")]
    _name: String,
    #[serde(rename = "maybe")]
    _maybe: Option<Named>,
}

#[derive(Debug, Deserialize, PartialEq)]
enum Shape {
    Point,
    Circle(f64),
    Pair(i64, i64),
    Box { width: u64 },
}

#[derive(Debug, Deserialize, PartialEq)]
struct Everything {
    flag: bool,
    small: i64,
    large: u64,
    fraction: f64,
    text: String,
    nothing: Option<String>,
    maybe: Option<Named>,
    count: Count,
    items: Vec<Named>,
    by_key: BTreeMap<String, Named>,
    shapes: Vec<Shape>,
    kept: Value,
    unit: (),
}

fn everything() -> Value {
    json!({
        "flag": true, "small": -3, "large": 18_446_744_073_709_551_615_u64, "fraction": 0.5,
        "text": "a \"quoted\" text", "nothing": null, "maybe": { "name": "m" }, "count": 7,
        "items": [{ "name": "a" }, { "name": "b" }], "by_key": { "k": { "name": "v" } },
        "shapes": ["Point", { "Circle": 1.5 }, { "Pair": [1, -2] }, { "Box": { "width": 4 } }],
        "kept": [1, { "x": null }], "unit": null, "other": [[], {}],
    })
}

#[test]
fn every_kind_of_value_is_read_as_serde_json_reads_it() {
    let expected = Everything {
        flag: true,
        small: -3,
        large: u64::MAX,
        fraction: 0.5,
        text: "a \"quoted\" text".to_owned(),
        nothing: None,
        maybe: Some(Named {
            name: "m".to_owned(),
        }),
        count: Count(7),
        items: vec![
            Named {
                name: "a".to_owned(),
            },
            Named {
                name: "b".to_owned(),
            },
        ],
        by_key: BTreeMap::from([(
            "k".to_owned(),
            Named {
                name: "v".to_owned(),
            },
        )]),
        shapes: vec![
            Shape::Point,
            Shape::Circle(1.5),
            Shape::Pair(1, -2),
            Shape::Box { width: 4 },
        ],
        kept: json!([1, { "x": null }]),
        unit: (),
    };
    let text = everything().to_string();
    assert_eq!(from_slice::<Everything>(text.as_bytes()).unwrap(), expected);
    assert_eq!(from_str::<Everything>(&text).unwrap(), expected);
    assert_eq!(from_value::<Everything>(everything()).unwrap(), expected);
    assert_eq!(
        serde_json::from_value::<Everything>(everything()).unwrap(),
        expected
    );
    from_str::<IgnoredAny>(&text).unwrap();
}

#[test]
fn a_struct_is_read_from_an_object_alone_at_any_depth() {
    let arrays = [
        json!(["n"]),
        json!({ "name": "n", "maybe": ["m"] }),
        json!([["a"]]),
        json!({ "k": ["v"] }),
        json!({ "Box": [4] }),
    ];
    assert!(serde_json::from_value::<Named>(arrays[0].clone()).is_ok());
    assert!(from_value::<Named>(arrays[0].clone()).is_err());
    assert!(from_slice::<Named>(br#"["n"]"#).is_err());
    assert!(serde_json::from_value::<Holder>(arrays[1].clone()).is_ok());
    assert!(from_value::<Holder>(arrays[1].clone()).is_err());
    assert!(serde_json::from_value::<Vec<Named>>(arrays[2].clone()).is_ok());
    assert!(from_value::<Vec<Named>>(arrays[2].clone()).is_err());
    assert!(from_value::<BTreeMap<String, Named>>(arrays[3].clone()).is_err());
    let variant = arrays[4].to_string();
    assert!(serde_json::from_str::<Shape>(&variant).is_ok());
    assert!(from_str::<Shape>(&variant).is_err());
    assert!(from_value::<Shape>(json!("Box")).is_err());
}

#[test]
fn a_value_of_another_kind_is_refused_naming_what_was_asked_for() {
    let refused = from_str::<Named>("5").unwrap_err().to_string();
    assert_eq!(
        refused,
        serde_json::from_str::<Named>("5").unwrap_err().to_string()
    );
    assert!(refused.contains("expected struct Named"), "{refused}");
}

#[test]
fn a_unit_variant_written_as_an_object_reads_its_value_as_nothing() {
    assert_eq!(
        from_str::<Shape>(r#"{"Point": null}"#).unwrap(),
        Shape::Point
    );
    assert!(serde_json::from_value::<Shape>(json!({ "Point": 1 })).is_err());
    assert!(from_value::<Shape>(json!({ "Point": 1 })).is_err());
}

#[test]
fn a_text_is_read_whole() {
    assert!(from_slice::<Named>(br#"{"name": "n"} {"#).is_err());
    assert!(from_slice::<Named>(b"{").is_err());
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    assert!(from_str::<Value>(&deep).is_err());
    assert!(format!("{:?}", Strict(1)).contains("Strict"));
}
