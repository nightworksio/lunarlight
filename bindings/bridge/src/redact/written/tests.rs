use serde_json::{Value, json};

use super::{NotText, Writing, Written};
use crate::redact::{MARKER, Redactor};

/// What `written` answers of `text`, by its rules and its secrets.
fn text(written: &Written, text: &str) -> Value {
    let redactor = Redactor::new(written.rules(), &written.secrets()).unwrap();
    serde_json::from_str::<Value>(&redactor.text(text)).unwrap()["text"].clone()
}

#[test]
fn rules_name_each_value_by_its_place_and_write_none_of_them() {
    let mut writing = Writing::new("<gone>", true);
    writing.keys(json!({ "named": ["pin"] }));
    writing.shapes(vec![json!({ "name": "order", "pattern": "ord-[0-9]{4}" })]);
    writing.references(json!({ "named": ["secret"] }));
    writing.known(b"swordfish", Some("VAULT")).unwrap();
    writing.known(b"", Some("EMPTY")).unwrap();
    writing.known(b"marlin", None).unwrap();
    writing.handed(b"shown-1").unwrap();
    writing.handed(b"").unwrap();
    let written = writing.written();

    let rules: Value = serde_json::from_str(written.rules()).unwrap();
    assert_eq!(
        rules,
        json!({
            "marker": "<gone>",
            "named_known": true,
            "keys": { "named": ["pin"] },
            "shapes": [{ "name": "order", "pattern": "ord-[0-9]{4}" }],
            "references": { "named": ["secret"] },
            "known": [0, 1],
            "handed": [2],
        })
    );
    assert!(!written.rules().contains("swordfish"));
    assert_eq!(
        [
            written.marker(),
            &written.known().to_string(),
            &written.handed().to_string()
        ],
        ["<gone>", "2", "1"]
    );
    assert_eq!(written.secrets().len(), 3);
    assert_eq!(
        text(&written, "swordfish marlin ord-1234 pin=4 shown-1"),
        "[REDACTED:VAULT] <gone> <gone> pin=<gone> shown-1"
    );
}

#[test]
fn a_key_to_draw_markers_with_is_any_bytes_named_by_its_place() {
    let mut writing = Writing::new(MARKER, false);
    writing.known(b"swordfish", None).unwrap();
    let plain = writing.written();
    let written = plain.with_marker_key(&[0xff; 32]);
    // The rules it is made of stay as they are.
    assert_eq!(text(&plain, "swordfish"), json!(MARKER));
    assert_eq!(plain.secrets().len(), 1);
    let rules: Value = serde_json::from_str(written.rules()).unwrap();
    assert_eq!(rules["marker_key"], json!(1));
    assert_eq!([written.known(), written.secrets().len()], [1, 2]);
    let drawn = text(&written, "swordfish");
    assert!(
        drawn.as_str().unwrap().starts_with("[REDACTED:~"),
        "{drawn}"
    );
    assert_eq!(
        text(&written, "password=swordfish"),
        json!(format!("password={}", drawn.as_str().unwrap()))
    );

    // Another takes the place of the one before, which is held no more.
    let other = written.with_marker_key(&[0xfe; 32]);
    assert_eq!(other.rules(), written.rules());
    assert_eq!([other.known(), other.secrets().len()], [1, 2]);
    assert_ne!(text(&other, "swordfish"), drawn);

    // An empty one is no key, and never the same as none.
    let written = Written::shipped().with_marker_key(b"");
    let refused = Redactor::new(written.rules(), &written.secrets()).unwrap_err();
    assert_eq!(refused.kind, "marker_key");
}

#[test]
fn a_value_that_is_not_utf8_is_refused_and_not_held() {
    let mut writing = Writing::new(MARKER, false);
    assert_eq!(writing.known(b"\xFFkey", Some("K")), Err(NotText));
    assert_eq!(writing.handed(b"\xFE"), Err(NotText));
    let written = writing.written();
    assert_eq!(
        [written.known(), written.handed(), written.secrets().len()],
        [0, 0, 0]
    );
}

#[test]
fn the_rules_that_ship_write_the_marker_and_every_key_and_shape() {
    let shipped = Written::shipped();
    assert_eq!(
        serde_json::from_str::<Value>(shipped.rules()).unwrap(),
        json!({ "marker": MARKER, "named_known": false, "known": [], "handed": [] })
    );
    assert_eq!(
        [shipped.marker(), "0"],
        [MARKER, &shipped.known().to_string()]
    );
    assert_eq!(text(&shipped, "password=hunter2"), "password=[REDACTED]");
}

#[test]
fn a_value_with_a_text_of_its_own_is_named_by_its_place_beside_it() {
    let mut writing = Writing::new(MARKER, false);
    writing.known(b"swordfish", None).unwrap();
    writing.known_as(b"marlin", Some("B"), "<fish>").unwrap();
    writing.known_as(b"", None, "<none>").unwrap();
    assert!(matches!(
        writing.known_as(&[0xff], None, "<fish>"),
        Err(NotText)
    ));
    writing.shortest_known(7);
    writing.known(b"cod", Some("SHORT")).unwrap();
    let written = writing.written();
    let rules: Value = serde_json::from_str(written.rules()).unwrap();
    assert_eq!(
        rules["replaced"],
        json!([{ "text": "<fish>", "known": [1] }])
    );
    assert_eq!(rules["shortest_known"], json!(7));
    assert_eq!([written.known(), written.secrets().len()], [3, 3]);
    assert_eq!(
        text(&written, "swordfish marlin cod"),
        "[REDACTED] marlin cod"
    );
}
