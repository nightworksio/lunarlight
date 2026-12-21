//! The open types in Rust as the compiler takes them: those of
//! `tests/open/schema.json`, written under `tests/open/types/`, compiled
//! into this test and read from JSON, so what an open type holds and what
//! it refuses is run and not only written.

use lunarlight_codegen::{Generator, Language};
use lunarlight_schema::Schema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use self::types::{Colour, Confused, Held, Reach, ReachOption1, ReachOption2, Shape, Told};

/// The types as they are written. They are written as the generator writes
/// them, and not as rustfmt would.
#[rustfmt::skip]
#[path = "open/types/mod.rs"]
mod types;

/// The schema the types are written from.
const SCHEMA: &str = include_str!("open/schema.json");

/// The files of the types, as the compiler takes them.
const COMPILED: [(&str, &str); 16] = [
    ("colour.rs", include_str!("open/types/colour.rs")),
    ("confused.rs", include_str!("open/types/confused.rs")),
    ("held.rs", include_str!("open/types/held.rs")),
    ("left.rs", include_str!("open/types/left.rs")),
    ("left_side.rs", include_str!("open/types/left_side.rs")),
    ("mod.rs", include_str!("open/types/mod.rs")),
    ("reach.rs", include_str!("open/types/reach.rs")),
    (
        "reach_option1.rs",
        include_str!("open/types/reach_option1.rs"),
    ),
    (
        "reach_option2.rs",
        include_str!("open/types/reach_option2.rs"),
    ),
    ("right.rs", include_str!("open/types/right.rs")),
    ("right_side.rs", include_str!("open/types/right_side.rs")),
    ("shape.rs", include_str!("open/types/shape.rs")),
    (
        "shape_circle.rs",
        include_str!("open/types/shape_circle.rs"),
    ),
    ("shape_group.rs", include_str!("open/types/shape_group.rs")),
    ("tint.rs", include_str!("open/types/tint.rs")),
    ("told.rs", include_str!("open/types/told.rs")),
];

/// `value` read as a `T`, or what is wrong with it.
fn read<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|error| error.to_string())
}

/// `value`, read as a `T` that is written as it came.
fn kept<T: DeserializeOwned + Serialize>(value: &Value) -> Result<T, String> {
    let read: T = read(value)?;
    let written = serde_json::to_value(&read).map_err(|error| error.to_string())?;
    if written == *value {
        Ok(read)
    } else {
        Err(format!("{value} is written as {written}"))
    }
}

#[test]
fn the_types_are_what_the_generator_writes() {
    let model = Schema::read(SCHEMA).unwrap().model().unwrap();
    let files = Generator::new(Language::Rust).open().files(&model).unwrap();
    let written: Vec<(&str, &str)> = files
        .iter()
        .map(|file| (file.path(), file.text()))
        .collect();
    assert_eq!(written, COMPILED);
}

#[test]
fn a_string_a_closed_set_does_not_name_is_kept() {
    assert_eq!(kept::<Colour>(&json!("red")).unwrap(), Colour::Red);
    assert_eq!(
        kept::<Colour>(&json!("blue")).unwrap(),
        Colour::Unrecognised("blue".to_owned())
    );
    assert!(read::<Colour>(&json!(7)).is_err());
}

#[test]
fn a_tag_a_union_does_not_name_is_kept_whole() {
    let hexagon = json!({"kind": "hexagon", "side": 2, "of": {"a": [null]}});
    assert_eq!(
        kept::<Shape>(&hexagon).unwrap(),
        Shape::Unrecognised(hexagon.clone())
    );
    let group = json!({"kind": "group", "inside": hexagon, "count": 3});
    let Shape::Group(read) = kept::<Shape>(&group).unwrap() else {
        panic!("a group is read as one");
    };
    assert_eq!(read.rest.get("count"), Some(&3));
    assert_eq!(read.inside, Some(Box::new(Shape::Unrecognised(hexagon))));
}

#[test]
fn a_member_a_struct_does_not_have_is_read_past() {
    let circle = json!({"kind": "circle", "radius": 1.5, "colour": "mauve", "border": true});
    let Shape::Circle(read) = read(&circle).unwrap() else {
        panic!("a circle is read as one");
    };
    assert_eq!(read.radius.to_bits(), 1.5_f64.to_bits());
    assert_eq!(read.colour, Some(Colour::Unrecognised("mauve".to_owned())));
}

#[test]
fn a_tag_a_union_names_is_read_as_it_or_says_what_is_wrong() {
    let refused = |value: Value| read::<Shape>(&value).unwrap_err();
    assert_eq!(refused(json!({"kind": "circle"})), "missing field `radius`");
    assert_eq!(refused(json!({"radius": 1.0})), "missing field `kind`");
    assert_eq!(refused(json!("circle")), "missing field `kind`");
    assert_eq!(refused(json!({"kind": 7})), "`kind` is not a string");
}

#[test]
fn a_key_a_union_does_not_name_is_kept_and_one_it_does_is_read() {
    assert_eq!(
        kept::<Reach>(&json!("all")).unwrap(),
        Reach::ReachOption1(ReachOption1::All)
    );
    let only = ReachOption2 {
        only: vec![Colour::Green, Colour::Unrecognised("blue".to_owned())],
    };
    assert_eq!(
        kept::<Reach>(&json!({"only": ["green", "blue"]})).unwrap(),
        Reach::ReachOption2(only)
    );
    for unknown in [json!("some"), json!({"except": ["red"]})] {
        assert_eq!(
            kept::<Reach>(&unknown).unwrap(),
            Reach::Unrecognised(unknown)
        );
    }
    let none = "neither a string nor an object of one member";
    for wrong in [json!(1), json!({}), json!({"only": [], "except": []})] {
        assert_eq!(read::<Reach>(&wrong).unwrap_err(), none);
    }
    assert!(read::<Reach>(&json!({"only": 1})).is_err());
}

#[test]
fn an_option_is_never_taken_by_one_that_was_opened() {
    let right = json!({"side": "right"});
    assert!(matches!(
        kept::<Confused>(&right).unwrap(),
        Confused::Right(_)
    ));
    let left = json!({"side": "left", "tint": "dark"});
    assert!(matches!(
        kept::<Confused>(&left).unwrap(),
        Confused::Left(_)
    ));
    for unknown in [json!({"side": "top"}), json!({"tint": "dim"})] {
        assert!(read::<Confused>(&unknown).is_err());
    }
}

#[test]
fn options_no_value_could_be_two_of_hold_open_types() {
    let held = json!({"colour": "blue", "reach": "some", "shapes": [{"kind": "hexagon"}]});
    let Told::Held(read) = kept::<Told>(&held).unwrap() else {
        panic!("an object is read as one");
    };
    let Held { colour, reach, .. } = read;
    assert_eq!(colour, Colour::Unrecognised("blue".to_owned()));
    assert_eq!(reach, Some(Reach::Unrecognised(json!("some"))));
    assert_eq!(
        kept::<Told>(&json!("blue")).unwrap(),
        Told::String("blue".to_owned())
    );
}
