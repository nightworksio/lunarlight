//! One field asked about on its own, for a host that walks a value itself.

use super::*;

/// What [`Redactor::field`] answers for `value` under `name`, and what fired.
fn asked(redactor: &Redactor, name: &str, value: Value) -> (Field, Vec<(String, u64)>) {
    let mut report = Report::default();
    let field = redactor.field(name, value, &mut report);
    let fired = report.iter().map(|(rule, times)| (rule.to_owned(), times));
    (field, fired.collect())
}

#[test]
fn a_field_is_answered_as_an_object_of_it_alone_is() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .references(Keys::none().named(&["secret"]))
        .build()
        .unwrap();
    for name in ["password", "pass", "pwd", "secret", "note", "by hunter2"] {
        for value in [
            json!("hunter2"),
            json!("say hunter2"),
            json!("[REDACTED]"),
            json!(""),
            json!("passed"),
            json!("/home"),
            json!("SERVER_TOKEN"),
            json!(12),
            json!(-1.5),
            json!(true),
            json!(null),
            json!([]),
            json!({}),
            json!(["hunter2"]),
        ] {
            let whole = reported(&redactor, object([(name, value.clone())]));
            let (field, fired) = asked(&redactor, name, value);
            let left = match field.value {
                Under::Removed(marker) => Value::from(marker),
                Under::Left(value) => value,
            };
            assert_eq!((object([(field.name.as_str(), left)]), fired), whole);
        }
    }
}

#[test]
fn a_field_says_whether_a_key_removed_what_is_under_it_or_the_rules_over_text_did() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .build()
        .unwrap();
    let under = |name: &str, value: Value| asked(&redactor, name, value).0.value;
    let marker = || "[REDACTED]".to_owned();
    assert_eq!(
        under("note", json!("hunter2")),
        Under::Left(json!(marker()))
    );
    for value in [json!("hunter2"), json!(marker()), json!(1), json!([])] {
        assert_eq!(under("password", value), Under::Removed(marker()));
    }
    // An empty text says nothing of what a key does to a list.
    assert_eq!(under("note", json!([])), Under::Left(json!([])));
    assert_eq!(
        under("note", numbers(MOST_VALUES)),
        Under::Removed(marker())
    );
}
