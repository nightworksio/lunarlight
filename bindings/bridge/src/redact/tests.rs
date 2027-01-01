use jiff::SignedDuration;

use super::*;

fn made(rules: &str) -> Redactor {
    Redactor::new(rules, &[]).unwrap()
}

/// The secret handle of `value`, named `name` where it has a name.
fn secret(value: &str, name: Option<&str>) -> Secret {
    Secret::new(value.as_bytes(), name)
}

#[test]
fn what_is_left_out_is_what_ships() {
    // Built from pieces so that no scanner takes the source for a leak:
    // GitHub never issued it, as its last six characters are no checksum.
    let token = ["ghp", "_0123456789abcdefghij", "ABCDEFGHIJ012345"].concat();
    let answer = made("{}").text(&format!("password=hunter2 {token}"));
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["text"], "password=[REDACTED] [REDACTED]");
    assert_eq!(answer["report"]["key:password"], 1);
    assert_eq!(answer["report"].as_object().unwrap().len(), 2);
}

#[test]
fn a_known_value_is_written_by_its_name_where_the_rules_name_them() {
    let (vault, marlin) = (secret("swordfish", Some("VAULT")), secret("marlin", None));
    let answer = |rules: &str| {
        let redactor = Redactor::new(rules, &[&vault, &marlin]).unwrap();
        let said: Value = serde_json::from_str(&redactor.text("swordfish marlin")).unwrap();
        said["text"].clone()
    };
    assert_eq!(
        answer(r#"{ "named_known": true, "known": [0, 1] }"#),
        "[REDACTED:VAULT] [REDACTED]"
    );
    assert_eq!(
        answer(r#"{ "named_known": false, "known": [0, 1] }"#),
        "[REDACTED] [REDACTED]"
    );
    assert_eq!(answer(r#"{ "known": [0, 1] }"#), "[REDACTED] [REDACTED]");
    let refused = Redactor::new(r#"{ "named_known": "yes" }"#, &[]).unwrap_err();
    assert_eq!(refused.kind, "request");
}

#[test]
fn a_batch_of_texts_is_answered_as_each_text_is() {
    let redactor = made("{}");
    let lines = ["password=hunter2", "nothing here", ""];
    let answered: Value =
        serde_json::from_str(&redactor.texts(&json!(lines).to_string()).unwrap()).unwrap();
    let each: Vec<Value> = lines
        .iter()
        .map(|line| serde_json::from_str(&redactor.text(line)).unwrap())
        .collect();
    assert_eq!(answered, json!(each));
    assert_eq!(answered[0]["text"], "password=[REDACTED]");
    assert_eq!(redactor.texts("[]").unwrap(), "[]");
    let refused = redactor.texts(r#"["hunter2", 1]"#).unwrap_err();
    assert_eq!(refused.kind, "request");
    assert!(!refused.message.contains("hunter2"));
}

#[test]
fn each_rule_is_taken_as_it_is_given() {
    let rules = r#"{
        "marker": "[GONE]",
        "keys": { "sets": ["settings"], "named": ["pin"], "holding": ["code"], "ending": ["_word"] },
        "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{4}", "proof": "_w" }],
        "known": [0, 1]
    }"#;
    let (vault, marlin) = (secret("swordfish", Some("VAULT")), secret("marlin", None));
    let knowing = Redactor::new(rules, &[&vault, &marlin]).unwrap();
    let said = knowing.text("pin=1 zipcode=2 pass_word=3\nacme_wxyz swordfish marlin password=4");
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(
        said["text"],
        "pin=[GONE] zipcode=[GONE] pass_word=[GONE]\n[GONE] [GONE] [GONE] password=[GONE]"
    );
    assert_eq!(said["report"]["known:VAULT"], 1);
    for set in ["credentials", "private_content"] {
        let one = made(&format!(r#"{{ "keys": {{ "sets": ["{set}"] }} }}"#));
        let none = made(r#"{ "keys": {} }"#);
        let line = if set == "credentials" {
            "token=a"
        } else {
            "filename=a"
        };
        assert_ne!(one.text(line), none.text(line), "{set}");
    }
    let twice = made(
        r#"{ "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{4}", "proof": ["_w", "z$"] }] }"#,
    );
    let said: Value = serde_json::from_str(&twice.text("a acme_wxyz acme_wxyy")).unwrap();
    assert_eq!(said["text"], "a [REDACTED] acme_wxyy");
    let unproven = made(r#"{ "shapes": [{ "name": "acme", "pattern": "acme_[a-z]{4}" }] }"#);
    let said: Value = serde_json::from_str(&unproven.text("a acme_wxyz")).unwrap();
    assert_eq!(said["text"], "a [REDACTED]");
}

#[test]
fn a_rule_that_cannot_be_made_is_refused_by_its_kind() {
    let refused = |rules: &str| Redactor::new(rules, &[]).unwrap_err().kind;
    assert_eq!(refused(r#"{ "marker": "" }"#), "marker");
    assert_eq!(
        refused(r#"{ "shapes": [{ "name": "a", "pattern": "(?i)a" }] }"#),
        "pattern"
    );
    assert_eq!(
        refused(r#"{ "shapes": [{ "name": "a", "pattern": "b", "proof": "(?i)c" }] }"#),
        "pattern"
    );
    assert_eq!(refused(r#"{ "shapes": [{ "name": "a" }] }"#), "request");
    assert_eq!(refused(r#"{ "more": 1 }"#), "request");
    assert_eq!(refused(r#"{ "shapes": [{ "standard": 99 }] }"#), "request");
    // A known value is a handle the call is handed, and never text.
    assert_eq!(refused(r#"{ "known": [0] }"#), "request");
    assert_eq!(
        refused(r#"{ "known": [{ "value": "hunter2" }] }"#),
        "request"
    );
    let marker = Redactor::new(r#"{ "marker": "" }"#, &[]).unwrap_err();
    assert_eq!(marker.detail["marker"], "");
    let pattern = Redactor::new(
        r#"{ "shapes": [{ "name": "a", "pattern": "(?i)a" }] }"#,
        &[],
    )
    .unwrap_err();
    assert_eq!(pattern.detail["name"], "a");
    assert!(pattern.detail["reason"].is_string());
    // Known values too many to look for at once are about none of them,
    // and say nothing but their kind and its sentence.
    let known = failed(RuleError::Known);
    assert_eq!(known.kind, "known");
    assert_eq!(known.message, RuleError::Known.to_string());
    assert!(known.detail.is_empty());
    // A text that replaces a value may hold one, and is not quoted either.
    let secret = Secret::new(b"hunter2", None);
    let rules = r#"{ "replaced": [{ "text": "<hunter2>", "known": [0] }] }"#;
    let replacement = Redactor::new(rules, &[&secret]).unwrap_err();
    assert_eq!(replacement.kind, "replacement");
    assert!(!replacement.message.contains("hunter2"));
    assert!(replacement.detail.is_empty());
}

#[test]
fn a_value_is_replaced_by_its_own_text_and_a_short_one_is_told_of() {
    let secrets = [
        Secret::new(b"hunter2", Some("DB")),
        Secret::new(b"swordfish", None),
        Secret::new(b"ab", Some("SHORT")),
        Secret::new(b"c", None),
    ];
    let secrets: Vec<&Secret> = secrets.iter().collect();
    let rules = r#"{ "known": [0, 2], "shortest_known": 3,
        "replaced": [{ "text": "<gone>", "known": [1, 3] }] }"#;
    let redactor = Redactor::new(rules, &secrets).unwrap();
    let said: Value = serde_json::from_str(&redactor.text("hunter2 swordfish ab c")).unwrap();
    assert_eq!(said["text"], "[REDACTED] <gone> ab c");
    assert_eq!(redactor.left_out(), r#"["SHORT",null]"#);
    for refused in [
        r#"{ "shortest_known": 0 }"#,
        r#"{ "replaced": [{ "text": "<gone>", "known": [9] }] }"#,
        r#"{ "replaced": [{ "text": "<gone>" }] }"#,
    ] {
        let error = Redactor::new(refused, &secrets).unwrap_err();
        assert_eq!(error.kind, Failure::REQUEST, "{refused}");
    }
}

#[test]
fn keys_put_together_in_order_name_the_first_that_holds_a_key() {
    let ordered = |keys: &str| {
        let said = made(&format!(r#"{{ "keys": {keys} }}"#)).text("Password=1 token=2");
        serde_json::from_str::<Value>(&said).unwrap()["report"].clone()
    };
    let first = ordered(r#"[{ "named": ["Password"] }, { "set": "credentials" }]"#);
    assert_eq!(first["key:Password"], 1);
    let then = ordered(r#"[{ "set": "credentials" }, { "named": ["Password"] }]"#);
    assert_eq!(then["key:password"], 1);
    let every = ordered(
        r#"[{ "set": "private_content" }, { "set": "settings" }, { "holding": ["ken"] }, { "ending": ["word"] }]"#,
    );
    assert_eq!(every.as_object().unwrap().len(), 2, "{every}");
    assert_eq!(ordered("[]"), json!({}));
}

#[test]
fn a_shape_that_ships_is_named_by_its_place_and_one_of_ones_own_is_checked() {
    let names: Vec<String> = serde_json::from_str(&standard().unwrap()).unwrap();
    let github = names.iter().position(|name| name == "github").unwrap();
    let token = ["ghp", "_0123456789abcdefghij", "ABCDEFGHIJ012345"].concat();
    let only = made(&format!(r#"{{ "shapes": [{{ "standard": {github} }}] }}"#));
    let said: Value = serde_json::from_str(&only.text(&token)).unwrap();
    assert_eq!(said["text"], "[REDACTED]");
    assert_eq!(MARKER, "[REDACTED]");
    assert_eq!(
        check_shape(r#"{ "name": "a", "pattern": "a", "proof": "a" }"#),
        Ok(())
    );
    assert_eq!(
        check_shape(r#"{ "name": "a", "pattern": "(?i)a" }"#)
            .unwrap_err()
            .kind,
        "pattern"
    );
    assert_eq!(
        check_shape(r#"{ "name": "a" }"#).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_segment_after_a_prefix_is_a_shape_too() {
    let rules = r#"{ "shapes": [{ "name": "reset", "after": "/password/reset/" }] }"#;
    let said: Value =
        serde_json::from_str(&made(rules).text("GET /password/reset/a1b2c3?x=1")).unwrap();
    assert_eq!(said["text"], "GET /password/reset/[REDACTED]?x=1");
    assert_eq!(said["report"]["shape:reset"], 1);
    assert_eq!(
        check_shape(r#"{ "name": "reset", "after": "/password/reset/" }"#),
        Ok(())
    );
    let refused = check_shape(r#"{ "name": "reset", "after": "" }"#).unwrap_err();
    assert_eq!(refused.kind, "pattern");
    assert_eq!(refused.detail["name"], "reset");
    assert_eq!(
        check_shape(r#"{ "name": "reset", "after": "/a/", "proof": "x" }"#)
            .unwrap_err()
            .kind,
        "request"
    );
    assert_eq!(
        check_shape(r#"{ "standard": 9999 }"#).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_shape_of_ones_own_holds_to_the_checksum_it_names() {
    let rules = r#"{ "shapes": [{ "name": "account", "pattern": "account ([A-Z0-9 ]+)", "checksum": "iban" }] }"#;
    let said: Value = serde_json::from_str(
        &made(rules).text("account BE68 5390 0754 7034 2026, account BE69 5390 0754 7034"),
    )
    .unwrap();
    assert_eq!(
        said["text"],
        "account [REDACTED] 2026, account BE69 5390 0754 7034"
    );
    assert_eq!(said["report"]["shape:account"], 1);
    let proven = r#"{ "shapes": [{ "name": "n", "pattern": "n ([0-9]+)", "proof": "^1", "checksum": "bsn" }] }"#;
    let said: Value = serde_json::from_str(&made(proven).text("n 123456782 n 725763863")).unwrap();
    assert_eq!(said["text"], "n [REDACTED] n 725763863");
    assert_eq!(
        check_shape(r#"{ "name": "a", "pattern": "a", "checksum": "bsn" }"#),
        Ok(())
    );
    let unknown =
        check_shape(r#"{ "name": "a", "pattern": "a", "checksum": "luhn" }"#).unwrap_err();
    assert_eq!(unknown.kind, "request");
    assert_eq!(unknown.message, "there is no checksum luhn");
    let misspelt =
        check_shape(r#"{ "name": "a", "pattern": "a", "checksum": "ibn" }"#).unwrap_err();
    assert_eq!(misspelt.kind, "request");
    assert_eq!(
        misspelt.message,
        "there is no checksum ibn; the nearest is iban"
    );
    assert_eq!(
        Redactor::new(
            r#"{ "shapes": [{ "name": "a", "pattern": "a", "checksum": "luhn" }] }"#,
            &[]
        )
        .unwrap_err()
        .kind,
        "request"
    );
    let names: Vec<String> = serde_json::from_str(&standard().unwrap()).unwrap();
    for name in ["iban", "bsn"] {
        assert!(names.iter().any(|shape| shape == name), "{name}");
    }
}

#[test]
fn a_value_is_redacted_as_json() {
    let redactor = made("{}");
    let answer = redactor.value(r#"{"password":"hunter2","n":1}"#).unwrap();
    assert_eq!(
        answer,
        r#"{"report":{"key:password":1},"value":{"n":1,"password":"[REDACTED]"}}"#
    );
    assert_eq!(redactor.value("{").unwrap_err().kind, "request");
}

/// `inner` within `depth - 1` lists, so that a list or an object it opens
/// with is `depth` deep.
fn nested(depth: usize, inner: &str) -> String {
    let around = depth.saturating_sub(1);
    format!("{}{inner}{}", "[".repeat(around), "]".repeat(around))
}

/// The report of what the redactor answers for `json`, and whether the
/// password in it was redacted where it is.
fn answered(json: &str) -> (Value, bool) {
    let answer = made("{}").value(json).unwrap();
    let mut reader = serde_json::Deserializer::from_str(&answer);
    reader.disable_recursion_limit();
    let mut answer = Value::deserialize(&mut reader).unwrap();
    let held = answer.to_string().contains(r#"{"password":"[REDACTED]"}"#);
    (answer["report"].take(), held)
}

#[test]
fn a_value_is_redacted_to_the_redactors_depth_however_deep_it_is_written() {
    let password = r#"{"password":"x"}"#;
    assert_eq!(OPAQUE, MOST_DEPTH + 1);
    assert_eq!(
        answered(&nested(MOST_DEPTH, password)),
        (json!({ "key:password": 1 }), true)
    );
    for depth in [OPAQUE, OPAQUE + 1, 1_500, 100_000] {
        let answer = answered(&nested(depth, password));
        assert_eq!(answer, (json!({ "overlong": 1 }), false), "{depth}");
    }
    // Each list or object that deep is the marker, and counted, and nothing
    // in it is read: not even whether it is JSON.
    let two = format!(
        "{0}[[1], {{\"a\": [[2, x]]}}]{1}",
        "[".repeat(MOST_DEPTH - 1),
        "]".repeat(MOST_DEPTH - 1)
    );
    assert_eq!(answered(&two), (json!({ "overlong": 2 }), false));
}

#[test]
fn a_value_is_cut_where_the_redactor_stops_and_nowhere_else() {
    let deep = |depth: usize| nested(depth, "[1]");
    assert!(matches!(cut(&deep(OPAQUE - 1)), Cow::Borrowed(_)));
    assert!(matches!(cut(&deep(OPAQUE)), Cow::Borrowed(_)));
    let past = deep(OPAQUE + 1);
    let kept = cut(&past);
    assert_eq!(kept, nested(OPAQUE, "[]"));
    assert!(within(&kept, OPAQUE) && !within(&past, OPAQUE));
    // A list closed within one left unclosed is left out with it, so the
    // text is still unfinished.
    let unclosed = format!("{}[1]", "[".repeat(OPAQUE));
    assert_eq!(cut(&unclosed), "[".repeat(OPAQUE));
    // Brackets within a string are text, and an escaped quote or an escaped
    // backslash ends no string and is ended by none.
    let quoted = format!(
        r#"["{}\"{}\\", {{"a": "]}}", "b": [1]}}]"#,
        "[".repeat(2_000),
        "{".repeat(2_000)
    );
    assert!(within(&quoted, 3));
    assert!(!within(&quoted, 2));
    assert!(matches!(cut(&quoted), Cow::Borrowed(_)));
    let inside = nested(OPAQUE, r#"["]]]", "\"[[", {"k": "}"}]"#);
    assert_eq!(cut(&inside), nested(OPAQUE, "[]"));
    let around = format!(r#"[{}, "]]]", "\\"]"#, nested(OPAQUE - 1, r#"[["["]]"#));
    let kept = format!(r#"[{}, "]]]", "\\"]"#, nested(OPAQUE - 1, "[]"));
    assert_eq!(cut(&around), kept);
}

#[test]
fn a_value_that_is_not_json_is_refused_however_deep_it_is() {
    let redactor = made("{}");
    let unclosed = "[".repeat(OPAQUE + 5);
    assert_eq!(redactor.value(&unclosed).unwrap_err().kind, "request");
    assert_eq!(redactor.value("[1] 2").unwrap_err().kind, "request");
    assert_eq!(redactor.value("]]]").unwrap_err().kind, "request");
}

#[test]
fn a_stream_answers_as_the_text_does_and_keeps_its_report() {
    let redactor = made("{}");
    let mut whole = redactor.stream(None);
    let mut out = whole.push(b"password=hun");
    out.extend(whole.push(b"ter2\n"));
    out.extend(whole.finish());
    assert_eq!(out, b"password=[REDACTED]\n");
    assert_eq!(whole.report(), r#"{"key:password":1}"#);

    let mut short = redactor.stream(Some(4));
    let mut out = short.push(b"password=hunter2");
    out.extend(short.finish());
    assert_eq!(out, b"[REDACTED]");
}

#[test]
fn a_value_of_more_values_than_the_engine_reads_is_refused_as_the_engine_refuses_it() {
    let most = lunarlight_redact::MOST_VALUES;
    let numbers = |items: usize| format!("[{}7]", "7,".repeat(items - 1));
    let redactor = made("{}");
    let at: Value = serde_json::from_str(&redactor.value(&numbers(most - 1)).unwrap()).unwrap();
    assert_eq!(at["value"].as_array().map(Vec::len), Some(most - 1));
    assert_eq!(at["report"], json!({}));
    let past = redactor.value(&numbers(most)).unwrap_err();
    assert_eq!(past.kind, "too_many");
    assert_eq!(
        past.message,
        "the value holds more than 1000000 values, which is more than is read"
    );
}

#[test]
fn a_gate_finds_what_it_was_given_however_it_is_written() {
    let gate = Gate::new(&[&secret("hunter2", None), &secret(" ", None)]).unwrap();
    assert!(gate.finds(b"a hunter2 b"));
    assert!(gate.finds(b"aHVudGVyMg"));
    assert!(!gate.finds(b"hunter 2"));
    assert!(!Gate::new(&[]).unwrap().finds(b"anything"));
    assert!(format!("{gate:?}").contains("secrets: 1"));
    let failure = Gate::new(&[&Secret::new(&[0xff, b'h'], None)]).unwrap_err();
    assert_eq!(
        (failure.kind, failure.message.as_str()),
        ("request", "a secret held in a text is not UTF-8")
    );
}

#[test]
fn a_gate_checks_a_text_and_what_a_redactor_left_of_one() {
    let gate = Gate::new(&[&secret("hunter2", None)]).unwrap();
    assert_eq!(gate.check("all clear").as_deref(), Ok("all clear"));
    let leak = gate.check("say aHVudGVyMg").unwrap_err();
    assert_eq!(leak.kind, "leak");
    assert!(!leak.message.contains("hunter2"), "{leak}");
    let redactor = Redactor::new(r#"{ "known": [0] }"#, &[&secret("hunter2", None)]).unwrap();
    assert_eq!(
        gate.redacted(&redactor, "x hunter2").as_deref(),
        Ok("x [REDACTED]")
    );
    let blind = made("{}");
    assert_eq!(gate.redacted(&blind, "x hunter2").unwrap_err().kind, "leak");
}

#[test]
fn values_are_compared_by_the_shapes_given() {
    let uuid = r#"["0f8fad5b-d9cb-469f-a165-70867728950e"]"#;
    let other = r#"["7c9e6679-7425-40de-944c-e07fc1f90ae7"]"#;
    let alike = |uuids, hex: &[u32], moments| Alike::new(uuids, hex, moments);
    assert_eq!(
        alike(true, &[], false).difference(uuid, other).unwrap(),
        "null"
    );
    assert_eq!(
        alike(false, &[], false).difference(uuid, other).unwrap(),
        r#"["/0"]"#
    );
    let (one, two) = (r#"{"a": "abcd"}"#, r#"{"a": "0123"}"#);
    assert_eq!(
        alike(false, &[4], false).difference(one, two).unwrap(),
        "null"
    );
    assert_eq!(
        alike(false, &[3], false).difference(one, two).unwrap(),
        r#"["/a"]"#
    );
    let moments = (
        r#""2026-12-07T10:00:00Z""#,
        r#""2025-01-01T00:00:00+01:00""#,
    );
    assert_eq!(
        alike(false, &[], true)
            .difference(moments.0, moments.1)
            .unwrap(),
        "null"
    );
    assert_eq!(
        alike(true, &[32], false)
            .difference(moments.0, moments.1)
            .unwrap(),
        r#"[""]"#
    );
    let held = r#"{"doc": "{\"n\": 1}"}"#;
    let taken = r#"{"doc": "{\"n\": 2}"}"#;
    assert_eq!(
        alike(false, &[], false).difference(held, taken).unwrap(),
        r#"["/doc","/n"]"#
    );
}

#[test]
fn a_value_that_is_no_json_the_engine_reads_is_refused() {
    let alike = Alike::new(true, &[32], true);
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    assert_eq!(alike.difference(&deep, "[]").unwrap_err().kind, "request");
    assert_eq!(alike.difference("[]", &deep).unwrap_err().kind, "request");
    assert_eq!(alike.difference("[1,", "[]").unwrap_err().kind, "request");
    assert_eq!(
        alike.difference("[]", r#"["\ud800"]"#).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_value_is_spelled_by_the_name_of_its_spelling() {
    let spelled_as = |spelling: &str, value: &str| {
        spelled(spelling, &secret(value, Some("PIN"))).map(|spelled| {
            assert_eq!(spelled.name(), Some("PIN"));
            crate::testing::text(&spelled).to_owned()
        })
    };
    assert_eq!(spelled_as("written", "a b/c").unwrap(), "a b/c");
    assert_eq!(spelled_as("base64", "a b/c").unwrap(), "YSBiL2M=");
    assert_eq!(spelled_as("base64url_unpadded", "??>").unwrap(), "Pz8-");
    let refused = spelled_as("rot13", "hunter2").unwrap_err();
    assert_eq!(refused.kind, "request");
    assert_eq!(refused.message, "there is no spelling rot13");
    let slip = spelled_as("base64-url", "hunter2").unwrap_err();
    assert_eq!(
        slip.message,
        "there is no spelling base64-url; did you mean base64url?"
    );
    let bytes = Secret::new(&[0xff], None);
    assert_eq!(spelled("base64", &bytes).unwrap_err().kind, "request");
    let texts = |value: &str, either_case: bool| -> Vec<String> {
        let spelled = spellings(&secret(value, Some("PIN")), either_case).unwrap();
        assert!(
            spelled
                .iter()
                .all(|spelling| spelling.name() == Some("PIN"))
        );
        spelled
            .iter()
            .map(|spelling| crate::testing::text(spelling).to_owned())
            .collect()
    };
    assert_eq!(texts("a b", false), ["a b", "YSBi"]);
    assert_eq!(texts(" ", true), [""; 0]);
    let cased = texts("é", true);
    assert!(cased.contains(&"w6k=".to_owned()) && cased.contains(&"W6K=".to_owned()));
    assert_eq!(spellings(&bytes, false).unwrap_err().kind, "request");
}

#[test]
fn a_spelling_goes_where_its_value_may_for_as_long_as_it_may() {
    let value = secret("a b", Some("PIN"))
        .with_expires(1_800_000_000_000.0)
        .bound_to(&["api.example.com"], false)
        .unwrap();
    let instant = value.expires().map(|expires| expires.as_second());
    assert_eq!(instant, Some(1_800_000_000));
    let held = |spelled: &Secret| {
        assert_eq!(spelled.name(), Some("PIN"));
        assert_eq!(spelled.bound(), value.bound());
        assert_eq!(spelled.expires(), value.expires());
    };
    held(&spelled("base64url", &value).unwrap());
    let every = spellings(&value, true).unwrap();
    assert_ne!(every.len(), 0);
    every.iter().for_each(held);
}

#[test]
fn a_name_is_held_by_keys_in_either_form_they_are_written_in() {
    let words = r#"{ "sets": ["credentials"], "ending": ["_pin"] }"#;
    let pieces = r#"[{ "set": "credentials" }, { "ending": ["_pin"] }]"#;
    for keys in [words, pieces] {
        assert_eq!(holds(keys, "DB_PASSWORD"), Ok(true));
        assert_eq!(holds(keys, "door_pin"), Ok(true));
        assert_eq!(holds(keys, "max_tokens"), Ok(false));
    }
    assert_eq!(holds("[]", "password"), Ok(false));
    for keys in ["", r#"{ "sets": ["none"] }"#, r#"[{ "words": ["a"] }]"#] {
        assert_eq!(holds(keys, "password").unwrap_err().kind, Failure::REQUEST);
    }
}

#[test]
fn a_reference_is_a_name_of_capitals_and_digits_within_its_bounds() {
    assert!(is_reference(b"SERVER_TOKEN"));
    assert!(!is_reference(b"server_token"));
    assert!(!is_reference(&[0xff]));
    assert!(is_reference(
        "A".repeat(REFERENCE_MOST_WORD_BYTES).as_bytes()
    ));
    assert!(!is_reference(
        "A".repeat(REFERENCE_MOST_WORD_BYTES + 1).as_bytes()
    ));
    let longest = format!("AB{}", "_A".repeat((REFERENCE_MOST_BYTES - 2) / 2));
    assert_eq!(longest.len(), REFERENCE_MOST_BYTES);
    assert!(is_reference(longest.as_bytes()));
    assert!(!is_reference(format!("{longest}B").as_bytes()));
}

#[test]
fn what_is_learned_is_removed_by_the_redactor_and_found_by_the_gate_it_hands_out() {
    let learned = Learned::new(r#"{ "marker": "[GONE]" }"#, 4, &[]).unwrap();
    learned.keep(&secret("hunter2", Some("DB"))).unwrap();
    let text_sent = r#"[{ "plain": "Bearer " }, { "secret": 0 }, { "secret": 1 }]"#;
    let (token, short) = (secret("tok_abcdef", None), secret("abc", None));
    learned.sent(text_sent, &[&token, &short]).unwrap();
    let said = learned
        .redactor()
        .unwrap()
        .text("hunter2 tok_abcdef abc Bearer");
    let said: Value = serde_json::from_str(&said).unwrap();
    assert_eq!(said["text"], "[GONE] [GONE] abc Bearer");
    assert_eq!(said["report"], json!({ "known": 1, "known:DB": 1 }));
    let gate = learned.gate().unwrap();
    assert!(gate.finds(b"a tok_abcdef") && !gate.finds(b"abc Bearer"));
    let crowded = Learned::new("{}", 4, &[])
        .unwrap()
        .crowded_past(1)
        .unwrap()
        .spelled()
        .unwrap();
    assert_eq!(crowded.crowded(), None);
    assert_eq!(crowded.many(), 1);
    assert_eq!(Learned::new("{}", 4, &[]).unwrap().many(), 4096);
    crowded.keep(&secret("hunter2", None)).unwrap();
    crowded.keep(&secret("swordfish", None)).unwrap();
    assert_eq!(crowded.crowded(), Some(2));
    assert_eq!(crowded.crowded(), None);
    let spelled = crowded.redactor().unwrap().text("aHVudGVyMg");
    assert!(spelled.contains("[REDACTED]"), "{spelled}");
}

#[test]
fn what_a_learned_is_made_of_is_refused_by_its_kind_and_quoted_nowhere() {
    let refused = Learned::new("{}", 0, &[]).unwrap_err();
    assert_eq!(
        (refused.kind, refused.message.as_str()),
        ("request", "the shortest value is 0")
    );
    assert_eq!(
        Learned::new(r#"{ "more": 1 }"#, 1, &[]).unwrap_err().kind,
        "request"
    );
    let pattern = r#"{ "shapes": [{ "name": "a", "pattern": "(?i)a" }] }"#;
    assert_eq!(Learned::new(pattern, 1, &[]).unwrap_err().kind, "pattern");
    // A marker the redactor cannot have is refused once one is asked for,
    // as the engine refuses it.
    let unmade = Learned::new(r#"{ "marker": "" }"#, 1, &[]).unwrap();
    assert_eq!(unmade.redactor().unwrap_err().kind, "marker");
    assert_eq!(counted(3, "how many are many").unwrap().get(), 3);
    let learned = Learned::new("{}", 1, &[]).unwrap();
    assert_eq!(learned.crowded_past(0).unwrap_err().kind, "request");
    let unread = Secret::new(&[0xff, b'h'], None);
    let wrong = [
        learned.keep(&unread),
        learned.keep_until(&unread, 0.0),
        learned.sent(r#"[{ "hidden": "hunter2" }]"#, &[]),
        learned.sent(r#"[{ "secret": "hunter2" }]"#, &[]),
        learned.sent(r#"[{ "secret": 0 }]"#, &[]),
    ];
    for refused in wrong.map(Result::unwrap_err) {
        assert_eq!(refused.kind, "request");
        assert!(!refused.message.contains("hunter2"), "{refused}");
    }
}

#[test]
fn a_value_is_let_go_by_the_clock_the_host_reads_or_tells() {
    let told = Told::new();
    assert!(told.now().is_nan());
    let learned = Learned::new("{}", 4, &[]).unwrap().told(&told).unwrap();
    told.set(0.0);
    learned
        .keep_until(&secret("hunter2", None), 60_000.0)
        .unwrap();
    let said = |learned: &Learned| learned.redactor().unwrap().text("hunter2");
    assert!(said(&learned).contains("[REDACTED]"));
    // Held ten minutes past its expiry by default, and no longer.
    told.set(660_000.0);
    assert!(said(&learned).contains("[REDACTED]"));
    told.set(660_001.0);
    assert!(said(&learned).contains("hunter2"), "it expired");
    // Held past its expiry by the margin, and read through a function.
    let margined = Learned::new("{}", 4, &[])
        .unwrap()
        .timed(|| 61_000.0)
        .unwrap()
        .margin(10.0)
        .unwrap()
        .retained(1.0)
        .unwrap();
    margined
        .keep_until(&secret("hunter2", None), 60_000.0)
        .unwrap();
    assert!(said(&margined).contains("[REDACTED]"));
    // A clock that cannot be read lets nothing go.
    let unread = Learned::new("{}", 4, &[])
        .unwrap()
        .timed(|| f64::NAN)
        .unwrap();
    unread.keep_until(&secret("hunter2", None), -1.0).unwrap();
    assert!(said(&unread).contains("[REDACTED]"));
    assert_eq!(
        Learned::new("{}", 1, &[])
            .unwrap()
            .margin(f64::NAN)
            .unwrap_err()
            .kind,
        "request"
    );
    assert_eq!(
        Learned::new("{}", 1, &[])
            .unwrap()
            .retained(1e300)
            .unwrap_err()
            .kind,
        "request"
    );
}

/// How values are held is set for every handle of them, and settled by the
/// first of them, or by what asks of what is held: none of it is changed for
/// the others from then on.
#[test]
fn how_values_are_held_is_set_on_every_handle_before_the_first_and_refused_after() {
    let fresh = || Learned::new("{}", 4, &[]).unwrap();
    let held = secret("hunter2", None);
    let settles: [fn(&Learned, &Secret); 6] = [
        |learned, held| learned.keep(held).unwrap(),
        |learned, held| learned.keep_until(held, 0.0).unwrap(),
        |learned, held| learned.sent(r#"[{ "secret": 0 }]"#, &[held]).unwrap(),
        |learned, _| assert_eq!(learned.crowded(), None),
        |learned, _| drop(learned.redactor().unwrap()),
        |learned, _| drop(learned.gate().unwrap()),
    ];
    for settle in settles {
        let learned = fresh();
        // A set on one handle is a set on each, and asking how many are many
        // settles nothing.
        let other = learned.crowded_past(7).unwrap();
        assert_eq!((learned.many(), other.many()), (7, 7));
        learned.crowded_past(8).unwrap();
        settle(&other, &held);
        assert_eq!((learned.many(), other.many()), (8, 8));
        for refused in [
            learned.timed(|| 0.0),
            learned.told(&Told::new()),
            learned.margin(1.0),
            learned.retained(1.0),
            learned.crowded_past(1),
            learned.spelled(),
        ] {
            let refused = refused.unwrap_err();
            assert_eq!(
                (refused.kind, refused.message.as_str()),
                (
                    "request",
                    "how the values are held is set before the first is learned"
                )
            );
        }
        // What was refused changed nothing, and what one learns both remove.
        assert_eq!(learned.many(), 8);
        other.keep(&held).unwrap();
        let text = learned.redactor().unwrap().text("hunter2 aHVudGVyMg");
        assert!(text.contains(r#""text":"[REDACTED] aHVudGVyMg""#), "{text}");
    }
    // A value that cannot be learned settles nothing.
    let learned = fresh();
    learned.keep(&Secret::new(&[0xff], None)).unwrap_err();
    assert!(learned.spelled().is_ok());
    assert!(!format!("{learned:?}").contains("hunter2"));
}

#[test]
fn a_poisoned_stage_is_taken_all_the_same() {
    let learned = Learned::new("{}", 4, &[]).unwrap();
    let poisoner = learned.clone();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _stage = poisoner.stage();
        panic!("poisoned");
    }));
    assert!(caught.is_err());
    learned.keep(&secret("hunter2", None)).unwrap();
    let text = learned.redactor().unwrap().text("hunter2");
    assert!(text.contains("[REDACTED]"), "{text}");
}

#[test]
fn a_secret_that_carries_its_expiry_is_held_a_margin_past_it_kept_or_sent() {
    let told = Told::new();
    let learned = Learned::new("{}", 4, &[]).unwrap().told(&told).unwrap();
    told.set(0.0);
    learned
        .keep(&secret("hunter2", Some("KEPT")).with_expires(60_000.0))
        .unwrap();
    let minted = secret("swordfish", None).with_expires(60_000.0);
    let sent = r#"[{ "plain": "Bearer " }, { "secret": 0 }]"#;
    learned.sent(sent, &[&minted]).unwrap();
    let said = |learned: &Learned| learned.redactor().unwrap().text("hunter2 swordfish");
    told.set(660_000.0);
    assert!(said(&learned).contains(r#""text":"[REDACTED] [REDACTED]""#));
    told.set(660_001.0);
    assert!(
        said(&learned).contains(r#""text":"hunter2 swordfish""#),
        "both expired"
    );
    // An expiry left out is none.
    assert!(
        secret("hunter2", None)
            .with_expires_if(None)
            .same(&secret("hunter2", None))
    );
    assert!(minted.same(&secret("swordfish", None).with_expires_if(Some(60_000.0))));
    // An expiry that cannot be read is the last instant there is.
    let unread = secret("hunter2", None).with_expires(f64::NAN);
    learned.keep(&unread).unwrap();
    told.set(1e15);
    assert!(said(&learned).contains("[REDACTED]"));
    assert!(
        !unread.same(&secret("hunter2", None)),
        "the expiry is a part of it"
    );
    assert_eq!(
        unread.text().unwrap().expires(),
        Some(Timestamp::MAX),
        "and crosses into a text"
    );
}

#[test]
fn a_duration_and_an_instant_are_read_as_the_host_gives_them() {
    assert_eq!(seconds(60.0).unwrap(), SignedDuration::from_mins(1));
    assert_eq!(seconds(0.001).unwrap(), SignedDuration::from_millis(1));
    assert_eq!(seconds(-1.5).unwrap(), SignedDuration::from_millis(-1_500));
    for wrong in [f64::NAN, f64::INFINITY, 1e300] {
        let refused = seconds(wrong).unwrap_err();
        assert_eq!(refused.kind, "request", "{wrong}");
        assert_eq!(
            refused.message,
            "the seconds are no duration: not a number, or past what one holds"
        );
    }
    let at = |millis: i64| Timestamp::from_millisecond(millis).unwrap();
    assert_eq!(instant(61_001.0, Timestamp::MIN), at(61_001));
    assert_eq!(instant(-1.0, Timestamp::MAX), at(-1));
    assert_eq!(instant(f64::NAN, Timestamp::MIN), Timestamp::MIN);
    assert_eq!(instant(f64::NAN, Timestamp::MAX), Timestamp::MAX);
    // Past the last instant there is, as a duration and as a time.
    for (millis, clamped) in [(1e300, Timestamp::MAX), (1e15, Timestamp::MAX)] {
        assert_eq!(instant(millis, Timestamp::MIN), clamped);
        assert_eq!(instant(-millis, Timestamp::MAX), Timestamp::MIN);
    }
    assert_eq!(instant(f64::INFINITY, Timestamp::MIN), Timestamp::MAX);
}

#[test]
fn a_number_is_read_and_written_to_its_last_bit() {
    // The least number above 0, and the first a host writes with an
    // exponent, cross as the host wrote them, and are written as
    // `JSON.stringify` writes them.
    let numbers = "[5e-324, 1e21, 0.30000000000000004]";
    assert_eq!(
        made("{}").value(numbers).unwrap(),
        r#"{"report":{},"value":[5e-324,1e+21,0.30000000000000004]}"#
    );
    let alike = Alike::new(false, &[], false);
    assert_eq!(alike.difference("[5e-324]", "[0]").unwrap(), r#"["/0"]"#);
    let written = "[1000000000000000000000]";
    assert_eq!(alike.difference("[1e21]", written).unwrap(), "null");
    let near = alike.difference("[0.30000000000000004]", "[0.3]").unwrap();
    assert_eq!(near, r#"["/0"]"#);
    let documents = (r#"{"doc": "[5e-324]"}"#, r#"{"doc": "[0]"}"#);
    let inside = alike.difference(documents.0, documents.1).unwrap();
    assert_eq!(inside, r#"["/doc","/0"]"#);
}

#[test]
fn a_refusal_a_host_makes_is_the_one_the_engine_tells() {
    let every = [
        (
            "marker",
            failed(RuleError::Marker {
                marker: "[".to_owned(),
            }),
        ),
        (
            "pattern",
            failed(RuleError::Pattern {
                name: "acme".to_owned(),
                reason: "it is unclosed".to_owned(),
            }),
        ),
        ("known", failed(RuleError::Known)),
        ("replacement", failed(RuleError::Replacement)),
        ("marker_key", failed(RuleError::MarkerKey)),
        (
            "too_many",
            Failure::new("too_many", lunarlight_redact::TooMany),
        ),
        ("leak", Failure::new("leak", lunarlight_redact::Leak)),
    ];
    let about = r#"{ "marker": "[", "name": "acme", "reason": "it is unclosed" }"#;
    for (kind, engine) in every {
        let made = refused(kind, about).unwrap();
        assert_eq!(made, engine, "{kind}");
        assert_eq!(made.kind, kind);
    }
    let blank = refused("marker", "{}").unwrap();
    assert_eq!(blank.detail["marker"], "");
    for (kind, about) in [("acme", "{}"), ("known", r#"{ "shape": "x" }"#)] {
        assert_eq!(refused(kind, about).unwrap_err().kind, "request");
    }
}

#[test]
fn what_is_taken_is_a_list_of_handles() {
    let redactor = Redactor::new(r#"{ "known": [0] }"#, &[&secret("swordfish", None)]).unwrap();
    let taken = redactor.taken("[REDACTED] swordfish password=hunter2");
    let texts: Vec<&str> = taken.iter().map(crate::testing::text).collect();
    assert_eq!(texts, ["swordfish", "hunter2"]);
    assert_eq!(redactor.taken("an ordinary line").len(), 0);
}

#[test]
fn a_scan_is_a_list_of_rules_and_places() {
    let redactor =
        Redactor::new(r#"{ "known": [0] }"#, &[&secret("swordfish", Some("DB"))]).unwrap();
    let found = redactor.scan("a line\n[REDACTED] swordfish password=hunter2");
    assert_eq!(
        serde_json::from_str::<Value>(&found).unwrap(),
        json!([
            { "rule": "known:DB", "offset": 18, "line": 2 },
            { "rule": "key:password", "offset": 37, "line": 2 },
        ])
    );
    assert_eq!(redactor.scan("an ordinary line"), "[]");
}

#[test]
fn markers_are_drawn_with_the_key_the_rules_name() {
    let key = secret("a key for tests, and for no log!!", Some("LOG_KEY"));
    let rules = r#"{ "marker_key": 0 }"#;
    let redactor = Redactor::new(rules, &[&key]).unwrap();
    let said: Value = serde_json::from_str(&redactor.text("password=hunter2")).unwrap();
    assert_eq!(said["text"], "password=[REDACTED:~d1c32dd6]");
    for (text, marker) in [
        ("[REDACTED:~d1c32dd6]", true),
        ("[REDACTED]", true),
        ("hunter2", false),
    ] {
        assert_eq!(redactor.is_marker(text), marker, "{text}");
    }
    let short = secret("hunter2", None);
    let refused = Redactor::new(rules, &[&short]).unwrap_err();
    assert_eq!(refused.kind, "marker_key");
    assert!(!refused.message.contains("hunter2"), "{refused}");
    assert_eq!(Redactor::new(rules, &[]).unwrap_err().kind, "request");
}

#[test]
fn a_name_and_a_value_handed_are_left_where_the_rules_say() {
    let token = secret("t0ken5ecret5", Some("STATUS"));
    let answer = |rules: &str, text: &str| {
        let redactor = Redactor::new(rules, &[&token]).unwrap();
        let said: Value = serde_json::from_str(&redactor.text(text)).unwrap();
        said["text"].clone()
    };
    let advice = "secret = \"SERVER_TOKEN\"\nAuthorization: Bearer [REDACTED:SERVER_TOKEN]";
    assert_eq!(
        answer(r#"{ "references": { "named": ["secret"] } }"#, advice),
        advice
    );
    assert_eq!(
        answer(r#"{ "references": [{ "named": ["secret"] }] }"#, advice),
        advice
    );
    assert_eq!(
        answer("{}", advice),
        "secret = \"[REDACTED]\"\nAuthorization: [REDACTED]"
    );
    let shown = "token: t0ken5ecret5, xt0ken5ecret5";
    assert_eq!(
        answer(r#"{ "known": [0], "handed": [0] }"#, shown),
        "token: t0ken5ecret5, x[REDACTED]"
    );
    let unhanded = Redactor::new(r#"{ "handed": [1] }"#, &[&token]).unwrap_err();
    assert_eq!(unhanded.kind, "request");
}

#[test]
fn values_learned_hand_none() {
    let refused = Learned::new(r#"{ "handed": [0] }"#, 1, &[]).unwrap_err();
    assert_eq!((refused.kind, refused.message.as_str()), ("request", HANDS));
    assert!(Learned::new(r#"{ "references": {} }"#, 1, &[]).is_ok());
}
