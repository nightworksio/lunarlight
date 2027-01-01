//! What a type in Rust prints of a secret it holds, as the compiler takes it:
//! the types of `tests/secret/schema.json`, written under
//! `tests/secret/types/` with their defaults, one `Option` and the fields of
//! a variant in it, and under `tests/secret/open/` as open types, compiled
//! into this test, read from JSON and printed.

use std::fmt::Debug;

use lunarlight_codegen::{Generator, Language};
use lunarlight_schema::{Limits, Schema};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use self::types::{_Secret, Account, AccountLevel, Auth, Depths, LoginValue, Tokens};

#[path = "secret/open/mod.rs"]
#[expect(
    clippy::option_option,
    reason = "a field that may be left out and may be null is one of each, as the generator writes it by default"
)]
mod open;
#[path = "secret/types/mod.rs"]
mod types;

/// The schema the types are written from.
const SCHEMA: &str = include_str!("secret/schema.json");

/// The value each secret below holds, and the one what is none holds.
const HIDDEN: &str = "hunter2";
const SEEN: &str = "seen";

/// What is said of a value that holds a secret and is not of its type.
const UNSAID: &str = "a value that holds a secret is not of its type";

/// The files of `tests/secret/<directory>/`, each its name and its text as
/// the compiler takes it.
macro_rules! compiled {
    ($directory:literal, $($file:literal),+ $(,)?) => {
        &[$(($file, include_str!(concat!("secret/", $directory, "/", $file)))),+]
    };
}

/// The open types.
const OPEN: &[(&str, &str)] = compiled![
    "open",
    "account.rs",
    "account_either.rs",
    "account_level.rs",
    "auth.rs",
    "auth_basic.rs",
    "auth_key.rs",
    "depths.rs",
    "depths_option.rs",
    "depths_option_key.rs",
    "depths_union.rs",
    "depths_union_a.rs",
    "depths_union_b.rs",
    "held.rs",
    "login.rs",
    "login_value.rs",
    "mod.rs",
    "token.rs",
    "tokens.rs",
];

/// The types with their defaults, one `Option` and a variant's fields in it.
const TYPES: &[(&str, &str)] = compiled![
    "types",
    "account.rs",
    "account_either.rs",
    "account_level.rs",
    "auth.rs",
    "depths.rs",
    "depths_option.rs",
    "depths_option_key.rs",
    "depths_union.rs",
    "held.rs",
    "login.rs",
    "login_value.rs",
    "mod.rs",
    "token.rs",
    "tokens.rs",
];

/// `value` read as a `T`, or what is wrong with it.
fn read<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|error| error.to_string())
}

/// What a `Debug` of `value` prints, in both its forms.
fn printed(value: &impl Debug) -> String {
    format!("{value:?}\n{value:#?}")
}

fn written(value: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

#[test]
fn the_types_are_what_the_generator_writes() {
    let schema = Schema::read_marking("", &[("", SCHEMA)], Limits::new(), "x-secret");
    let model = schema.unwrap().model().unwrap();
    let rust = Generator::new(Language::Rust);
    for (generator, compiled) in [
        (rust.clone().open(), OPEN),
        (rust.defaults().single_option().fields_in_place(), TYPES),
    ] {
        let files = generator.files(&model).unwrap();
        let written: Vec<(&str, &str)> = files
            .iter()
            .map(|file| (file.path(), file.text()))
            .collect();
        assert_eq!(written, compiled);
    }
}

/// An account whose every secret is [`HIDDEN`], and what is none [`SEEN`].
fn account(auth: &Value) -> Value {
    json!({
        "name": SEEN,
        "pin": 1234,
        "tokens": [HIDDEN],
        "login": {"user": HIDDEN, "pin": 1234},
        "auth": auth,
        "either": HIDDEN,
        "level": "low",
        "tags": [SEEN],
    })
}

#[test]
fn no_secret_is_printed_whatever_holds_it() {
    let basic = json!({"kind": "basic", "pass": HIDDEN, "note": SEEN, "tries": 3});
    let held = account(&basic);
    let key = json!({"kind": "key", "id": HIDDEN, "of": held, "more": HIDDEN});
    for value in [held, account(&key)] {
        let read: Account = read(&value).unwrap();
        let said = printed(&read);
        assert!(!said.contains(HIDDEN) && !said.contains("1234"), "{said}");
        assert!(said.contains("[REDACTED]") && said.contains(SEEN), "{said}");
        // What is sent is what it is.
        assert_eq!(written(&read).unwrap(), value);
    }
    let Auth::Key { id, of, rest } = read(&key).unwrap() else {
        panic!("a key is read as one");
    };
    assert_eq!(id.map(_Secret::into_exposed), Some(HIDDEN.to_owned()));
    assert!(!printed(&rest).contains(HIDDEN));
    let of = of.map(_Secret::into_exposed).unwrap();
    assert!(!printed(&of).contains(HIDDEN));
}

#[test]
fn a_secret_hands_its_value_over_where_it_is_asked_to() {
    let login = LoginValue {
        user: HIDDEN.to_owned(),
        pin: None,
    };
    let secret = _Secret::new(login.clone());
    assert_eq!(secret.expose(), &login);
    assert_eq!(printed(&secret), "[REDACTED]\n[REDACTED]");
    assert_eq!(secret.clone(), secret);
    assert_eq!(secret.into_exposed(), login);
}

#[test]
fn what_is_wrong_with_a_secret_is_said_without_it() {
    let wrong = json!({"name": "a", "pin": HIDDEN});
    assert_eq!(read::<Account>(&wrong).unwrap_err(), UNSAID);
    let text = wrong.to_string();
    let error = serde_json::from_str::<Account>(&text).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(HIDDEN));
    // Of a type that holds none it is.
    assert!(
        read::<AccountLevel>(&json!(SEEN))
            .unwrap_err()
            .contains(SEEN)
    );
}

/// Each way a field that holds a secret is handed what is none of its type,
/// at each depth it may be, and the whole object that holds it.
fn wrongs() -> Vec<Value> {
    let fields = [
        ("bare", json!([HIDDEN])),
        ("bare", json!({ "a": HIDDEN })),
        ("nullable", json!([HIDDEN])),
        ("list", json!(HIDDEN)),
        ("list", json!([[HIDDEN]])),
        ("map", json!(HIDDEN)),
        ("map", json!({ "a": [HIDDEN] })),
        ("tuple", json!(HIDDEN)),
        ("tuple", json!([1, HIDDEN])),
        ("tuple", json!(["a", [HIDDEN]])),
        ("deep", json!(HIDDEN)),
        ("deep", json!({ "a": HIDDEN })),
        ("deep", json!({ "a": [HIDDEN] })),
        ("deep", json!({ "a": [[[HIDDEN]]] })),
        ("object", json!(HIDDEN)),
        ("object", json!({ "a": [HIDDEN] })),
        ("object", json!({ "a": HIDDEN, "b": [HIDDEN] })),
        ("union", json!(HIDDEN)),
        ("union", json!({ "kind": HIDDEN })),
        ("union", json!({ "kind": "a", "key": [HIDDEN] })),
        ("option", json!(HIDDEN)),
        ("option", json!({ "key": [HIDDEN] })),
        ("named", json!(HIDDEN)),
        ("named", json!([[HIDDEN]])),
    ];
    let held = fields.map(|(field, value)| json!({ "name": "a", field: value }));
    // A list of one text is no wrong: serde reads a struct from a list, each
    // field by its place, and the first is the name, which is no secret.
    [
        json!(HIDDEN),
        json!([[HIDDEN]]),
        json!({ "name": [HIDDEN] }),
    ]
    .into_iter()
    .chain(held)
    .collect()
}

#[test]
fn no_error_of_reading_says_a_secret_at_any_depth() {
    for wrong in wrongs() {
        let text = wrong.to_string();
        let errors = [
            read::<Depths>(&wrong).unwrap_err(),
            serde_json::from_str::<Depths>(&text)
                .unwrap_err()
                .to_string(),
        ];
        for error in errors {
            assert!(!error.contains(HIDDEN), "{text}: {error}");
            assert!(error.starts_with(UNSAID), "{text}: {error}");
        }
        // An open type reads a tag it does not name, and says no more.
        if let Err(error) = read::<open::Depths>(&wrong) {
            assert!(!error.contains(HIDDEN), "{text}: {error}");
        }
    }
    // A list that is a type of its own, and a type only a secret holds.
    assert_eq!(read::<Tokens>(&json!(HIDDEN)).unwrap_err(), UNSAID);
    assert_eq!(read::<LoginValue>(&json!(HIDDEN)).unwrap_err(), UNSAID);
}

#[test]
fn what_is_guarded_is_read_and_written_as_it_is() {
    let whole = json!({
        "name": SEEN,
        "bare": HIDDEN,
        "list": [HIDDEN],
        "map": { "a": HIDDEN },
        "tuple": [SEEN, HIDDEN],
        "deep": { "a": [[HIDDEN]] },
        "object": { "a": HIDDEN, "b": SEEN },
        "union": { "kind": "a", "key": HIDDEN },
        "option": { "key": HIDDEN },
        "named": [HIDDEN],
    });
    let read: Depths = read(&whole).unwrap();
    assert_eq!(written(&read).unwrap(), whole);
    let said = printed(&read);
    assert!(said.contains(SEEN) && !said.contains(HIDDEN), "{said}");
}

#[test]
fn a_field_left_out_is_what_its_schema_says() {
    let account: Account =
        read(&json!({"name": "a", "auth": {"kind": "basic", "pass": "b"}})).unwrap();
    assert_eq!(account.level, AccountLevel::High);
    assert_eq!(account.tags, Vec::<String>::new());
    let Some(Auth::Basic { note, tries, .. }) = account.auth.map(|auth| *auth) else {
        panic!("a basic one is read as one");
    };
    assert_eq!((note, tries), (None, 3));
    let null = json!({"kind": "basic", "pass": "b", "note": null, "tries": 1});
    // One `Option` reads a null as it reads a field left out.
    let read: Auth = read(&null).unwrap();
    assert_eq!(
        written(&read).unwrap(),
        json!({"kind": "basic", "pass": "b", "tries": 1})
    );
}

#[test]
fn a_value_a_union_was_not_generated_with_is_taken_for_a_secret() {
    let new = json!({"kind": "new", "pass": HIDDEN});
    let value = account(&new);
    let read: open::Account = read(&value).unwrap();
    let said = printed(&read);
    assert!(
        said.contains("Unrecognised") && !said.contains(HIDDEN),
        "{said}"
    );
    assert_eq!(written(&read).unwrap(), value);
    let Some(open::Auth::Unrecognised(held)) = read.auth.map(|auth| *auth) else {
        panic!("another tag is kept whole");
    };
    assert_eq!(held.expose(), &new);
    assert_eq!(held.into_exposed(), new);
}
