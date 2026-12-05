use serde_json::json;

use super::*;
use crate::testing::{joined, known, looks, pairs};

fn standard() -> Redactor {
    Redactor::builder().build().unwrap()
}

fn cleaned(redactor: &Redactor, mut value: Value) -> Value {
    redactor.value(&mut value);
    let once = value.clone();
    redactor.value(&mut value);
    assert_eq!(value, once, "redacting twice is redacting once");
    value
}

#[test]
fn text_with_nothing_to_remove_is_borrowed() {
    assert!(matches!(
        standard().text("an ordinary line"),
        Cow::Borrowed("an ordinary line")
    ));
}

#[test]
fn everything_that_ships_is_on_unless_it_is_replaced() {
    let text = joined("Authorization: Bearer ab<>c, db://u:p@h");
    assert_eq!(
        standard().text(&text),
        "Authorization: [REDACTED] db://[REDACTED]@h"
    );
    let only = Redactor::builder()
        .shapes(vec![Shape::new("ours", "db").unwrap()])
        .keys(Keys::none().named(&["pin"]))
        .known(known(&["Bearer"]))
        .marker("<gone>")
        .build()
        .unwrap();
    assert_eq!(
        only.text(&text),
        "Authorization: <gone> abc, <gone>://u:p@h"
    );
    assert_eq!(
        cleaned(&only, json!({ "pin": 1, "token": 2 })),
        json!({ "pin": "<gone>", "token": 2 })
    );
}

#[test]
fn what_is_under_a_key_goes_whole() {
    assert_eq!(
        cleaned(
            &standard(),
            json!({
                "headers": [{ "Authorization": ["one", "two"], "Accept": "text/html" }],
                "password": null,
                "token": { "nested": 1 },
                "count": 42,
                "done": true,
            })
        ),
        json!({
            "headers": [{ "Authorization": "[REDACTED]", "Accept": "text/html" }],
            "password": "[REDACTED]",
            "token": "[REDACTED]",
            "count": 42,
            "done": true,
        })
    );
}

#[test]
fn a_field_named_by_a_credential_is_renamed() {
    let redactor = Redactor::builder()
        .known(known(&["hunter2", "token"]))
        .build()
        .unwrap();
    assert_eq!(
        cleaned(
            &redactor,
            json!({ "by hunter2": { "a": "hunter2" }, "token": "x" })
        ),
        json!({ "by [REDACTED]": { "a": "[REDACTED]" }, "[REDACTED]": "[REDACTED]" })
    );
}

#[test]
fn fields_that_come_out_the_same_keep_no_value() {
    let redactor = Redactor::builder()
        .known(known(&["one1", "two2"]))
        .build()
        .unwrap();
    assert_eq!(
        cleaned(&redactor, json!({ "one1": 1, "two2": 2, "three": 3 })),
        json!({ "[REDACTED]": "[REDACTED]", "three": 3 })
    );
}

#[test]
fn a_key_that_a_marker_makes_is_a_key() {
    // Redacting twice would otherwise remove what redacting once left.
    let redactor = Redactor::builder()
        .known(known(&["hunter2"]))
        .marker("password")
        .build()
        .unwrap();
    assert_eq!(
        cleaned(&redactor, json!({ "hunter2": 1 })),
        json!({ "password": "password" })
    );
}

#[test]
fn a_report_names_the_rules_and_a_second_pass_reports_nothing() {
    let redactor = Redactor::builder()
        .known(vec![Secret::named("DB", "hunter2")])
        .build()
        .unwrap();
    let mut value = json!({ "api-key": "x", "said": ["hunter2", "db://u:p@h"] });
    let mut report = Report::default();
    redactor.value_reported(&mut value, &mut report);
    assert_eq!(
        report.iter().collect::<Vec<_>>(),
        [("key:api_key", 1), ("known:DB", 1), ("shape:login", 1)]
    );

    let mut again = Report::default();
    redactor.value_reported(&mut value, &mut again);
    assert!(again.is_empty());
    assert!(
        redactor
            .text_reported("now hunter2", &mut again)
            .ends_with("[REDACTED]")
    );
    assert_eq!(again.total(), 1);
}

#[test]
fn half_a_character_is_not_left_behind() {
    let redactor = Redactor::builder()
        .shapes(vec![Shape::new("byte", r"\xC3").unwrap()])
        .build()
        .unwrap();
    assert_eq!(
        redactor.text("\u{e9}\u{e9}n"),
        "[REDACTED]\u{fffd}[REDACTED]\u{fffd}n"
    );
}

#[test]
fn rules_that_cannot_be_kept_are_refused() {
    let refused = Redactor::builder().marker("**").build().unwrap_err();
    assert_eq!(refused.kind(), "marker");
}

#[test]
fn nothing_here_prints_a_known_value() {
    let builder = Redactor::builder().known(vec![Secret::named("DB", "hunter2")]);
    let redactor = builder.build().unwrap();
    let mut stream = redactor.stream();
    let _ = stream.push(b"on hunter2");
    for shown in [
        format!("{builder:?}"),
        format!("{redactor:?}"),
        format!("{stream:?}"),
    ] {
        assert!(shown.contains("DB"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(!shown.contains("104, 117, 110"), "{shown}");
    }
    assert!(format!("{stream:?}").contains("held: 10"), "{stream:?}");
}

/// If it were, each marker would uncover the key before it, and a line would be
/// read again for every key in it.
#[test]
fn a_marker_is_not_the_end_of_a_line() {
    for (text, expected) in [
        (
            "password: password: password: b \t",
            "password: password: password: [REDACTED] \t",
        ),
        (
            "Authorization: a Authorization: b c",
            "Authorization: a Authorization: [REDACTED]",
        ),
        ("password: the [REDACTED]", "password: the [REDACTED]"),
    ] {
        assert_eq!(standard().text(text), expected);
    }
}

/// A line is untrusted input, so no line may be read once for every place in it
/// where a rule could start. Bytes are counted and not seconds, which a busy
/// machine makes longer.
#[test]
fn twice_the_text_is_twice_the_work() {
    let keys = Redactor::builder().shapes(Vec::new()).build().unwrap();
    let work = |part: &str, length: usize| {
        let text = part.repeat(length.div_ceil(part.len()));
        looks(|| drop(keys.text(&text)))
    };
    for part in pairs() {
        let (once, twice) = (work(&part, 1_500), work(&part, 3_000));
        assert!(twice < once * 5 / 2, "{part:?} {once} {twice}");
        assert!(twice < 3_000 * 200, "{part:?} {twice}");
    }
}

/// `x` is found at the end of what is left each time, which would be a reading for
/// every one of them.
#[test]
fn a_text_is_read_a_few_times_at_most() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    let few = "ok\nxxx [REDACTED] y";
    assert_eq!(redactor.text(few), "ok\nxxx [REDACTED] y");
    assert_eq!(
        redactor.text("ok\naxx\nok"),
        "ok\na[REDACTED][REDACTED]\nok"
    );
    let many = format!("ok\na{}\n[REDACTED] ok", "x".repeat(99));
    assert_eq!(redactor.text(&many), "ok\n[REDACTED]\n[REDACTED] ok");
}

/// The last reading that may remove a match one at a time is the eighth.
#[test]
fn what_is_left_after_the_last_reading_goes_as_a_line() {
    let redactor = Redactor::builder()
        .keys(Keys::none())
        .shapes(vec![Shape::new("end", "x$").unwrap()])
        .build()
        .unwrap();
    let eight = redactor.text("ok\naxxxxxxxx\nok");
    assert_eq!(eight, format!("ok\na{}\nok", "[REDACTED]".repeat(8)));
    assert_eq!(redactor.text("ok\naxxxxxxxxx\nok"), "ok\n[REDACTED]\nok");
}

/// A marker ends the value that lines below a key are, as the end of the text
/// would. What was removed before cannot say how far the block went.
#[test]
fn a_marker_ends_a_block_and_a_blank_line_does_not() {
    for (text, expected) in [
        (
            "client_secret: |\n  a [REDACTED] c\n  b",
            "client_secret: |\n  [REDACTED] [REDACTED] c\n  b",
        ),
        (
            "client_secret: |\n  a\n   \n  b\nnext: 1",
            "client_secret: |\n  [REDACTED]\n   \n  [REDACTED]\nnext: 1",
        ),
    ] {
        assert_eq!(standard().text(text), expected);
    }
}

#[test]
fn a_builder_by_default_has_what_ships() {
    let text = "password: hunter2";
    let built = Builder::default().build().unwrap();
    assert_eq!(built.text(text), standard().text(text));
}
