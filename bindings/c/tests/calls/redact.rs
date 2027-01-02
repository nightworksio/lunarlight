//! `redact`: what the vectors do not ask of the redactor, the gate, the
//! values learned and the clock the host tells, answered as the bridge
//! answers it.

use std::ptr;

use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_c::redact::learned::{
    lunarlight_gate_check, lunarlight_learned_crowded, lunarlight_learned_keep,
    lunarlight_learned_keep_until_ms, lunarlight_learned_many, lunarlight_learned_new,
    lunarlight_learned_told, lunarlight_told_now_ms, lunarlight_told_set_ms,
    lunarlight_told_set_none,
};
use lunarlight_c::redact::{
    lunarlight_alike_new, lunarlight_redact_check_shape, lunarlight_redact_refused,
    lunarlight_redact_spelled, lunarlight_redact_spellings, lunarlight_redact_standard,
    lunarlight_redactor_new, lunarlight_redactor_stream, lunarlight_redactor_text,
    lunarlight_redactor_texts, lunarlight_stream_finish, lunarlight_stream_push,
};
use lunarlight_c::secret::{
    LunarlightSecret, lunarlight_secret_list_free, lunarlight_secret_list_len,
    lunarlight_secret_list_secret,
};
use serde_json::{Value, json};

use super::surface::redact::{
    Alike, Gate, Learned, Redactor, Told, holds, is_reference, spellings,
};
use super::surface::secret::Secret;
use super::surface::{self, Instant, Owned, called, checked};
use super::{NOT_UTF8, NOWHERE, answered, at, declined, nowhere, said};

/// No secrets at all.
const NONE: *const *const LunarlightSecret = ptr::null();

/// The refusal the engine tells of `kind` about `about`, read and freed.
fn refusal(
    kind: &str,
    about: &str,
) -> Result<lunarlight_bridge::Failure, lunarlight_bridge::Failure> {
    called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe {
            lunarlight_redact_refused(
                kind.as_ptr(),
                kind.len(),
                about.as_ptr(),
                about.len(),
                out,
                failure,
            )
        }
    })
    .map(surface::failed)
}

fn spelled(spelling: &str, value: &str) -> Result<String, lunarlight_bridge::Failure> {
    let value = Secret::new(value.as_bytes(), None);
    called(|out, failure| {
        // SAFETY: the spelling is lent for the call.
        unsafe {
            lunarlight_redact_spelled(
                spelling.as_ptr(),
                spelling.len(),
                value.0.lent(),
                out,
                failure,
            )
        }
    })
    .map(|made| String::from_utf8(Secret::handed(made).expose()).unwrap())
}

/// What the bridge spells `value` as, read as text.
fn spelled_here(spelling: &str, value: &str) -> Result<String, lunarlight_bridge::Failure> {
    let value = Held::new(value.as_bytes(), None);
    bridge::spelled(spelling, &value)
        .map(|spelled| String::from_utf8(spelled.expose().to_vec()).unwrap())
}

/// Each spelling of `value` through the ABI, and as the bridge answers it,
/// read as text.
fn spelled_every(value: &str, either_case: bool) -> (Vec<String>, Vec<String>) {
    let through = spellings(&Secret::new(value.as_bytes(), None), either_case).unwrap();
    let here = bridge::spellings(&Held::new(value.as_bytes(), None), either_case).unwrap();
    (
        through
            .iter()
            .map(|spelled| String::from_utf8(spelled.expose()).unwrap())
            .collect(),
        here.iter()
            .map(|spelled| String::from_utf8(spelled.expose().to_vec()).unwrap())
            .collect(),
    )
}

fn check_shape(shape: &str) -> Result<(), lunarlight_bridge::Failure> {
    checked(|failure| {
        // SAFETY: the shape is lent for the call.
        unsafe { lunarlight_redact_check_shape(shape.as_ptr(), shape.len(), failure) }
    })
}

#[test]
fn the_shapes_that_ship_and_the_spellings_are_the_bridge_s() {
    assert_eq!(
        answered(|out, failure| lunarlight_redact_standard(out, failure)),
        bridge::standard()
    );
    for shape in [
        r#"{ "name": "a", "pattern": "a", "proof": "a" }"#,
        r#"{ "name": "a", "pattern": "(?i)a" }"#,
        r#"{ "standard": 9999 }"#,
    ] {
        assert_eq!(check_shape(shape), bridge::check_shape(shape));
    }
    for (spelling, value) in [
        ("base64", "a b/c"),
        ("rot13", "hunter2"),
        ("base64-url", "x"),
    ] {
        assert_eq!(spelled(spelling, value), spelled_here(spelling, value));
    }
    for (value, either_case) in [("a b", false), ("é", true)] {
        let (through, here) = spelled_every(value, either_case);
        assert_eq!(through, here);
    }
    let bytes = Secret::new(&[0xff], None);
    let refused = spellings(&bytes, false).err().unwrap();
    assert_eq!(refused.kind, "request");
    for name in [&b"SERVER_TOKEN"[..], b"server_token", b"", b"\xff"] {
        assert_eq!(is_reference(name), bridge::is_reference(name));
    }
    let keys = r#"[{ "set": "credentials" }]"#;
    for (keys, name) in [(keys, "DB_PASSWORD"), (keys, "count"), ("{", "password")] {
        assert_eq!(holds(keys, name), bridge::holds(keys, name));
    }
}

#[test]
fn a_list_hands_over_each_secret_it_holds_and_none_past_its_end() {
    let value = Secret::new(b"hunt er", None);
    let made =
        called(|out, failure| lunarlight_redact_spellings(value.0.lent(), false, out, failure));
    let list = Owned::new(made.unwrap(), lunarlight_secret_list_free);
    let count = called(|out, failure| lunarlight_secret_list_len(list.lent(), out, failure));
    let count = count.unwrap();
    let at = |place| {
        called(|out, failure| lunarlight_secret_list_secret(list.lent(), place, out, failure))
            .map(Secret::handed)
    };
    assert!(count > 1 && at(0).is_ok() && at(count - 1).is_ok());
    for past in [count, usize::MAX] {
        let refused = at(past).err().unwrap();
        let why = format!("the list holds no secret at {past}");
        assert_eq!(said(&refused), ("request", why.as_str()));
    }
}

#[test]
fn a_refusal_a_host_makes_is_the_engine_s() {
    for (kind, about) in [
        ("marker", "{}"),
        ("leak", "{}"),
        ("too_many", "{}"),
        ("known", r#"{ "name": "DB", "reason": "it is blank" }"#),
        ("tired", "{}"),
    ] {
        assert_eq!(refusal(kind, about), bridge::refused(kind, about), "{kind}");
    }
    let lost = nowhere(|failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_refused(b"leak".as_ptr(), 4, b"{}".as_ptr(), 2, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
    let unread = called(|out, failure| {
        // SAFETY: both are lent for the call.
        unsafe { lunarlight_redact_refused(NOT_UTF8.as_ptr(), 2, b"{}".as_ptr(), 2, out, failure) }
    });
    assert_eq!(
        said(&declined(unread)),
        ("request", "the text is not UTF-8")
    );
}

/// Texts with and without a secret the standard shapes find.
const TEXTS: [&str; 4] = [
    "Authorization: Bearer abcdefghijklmnop",
    "",
    "plain",
    "a@example.com wrote to b@example.com",
];

#[test]
fn a_batch_of_texts_is_answered_as_each_text_is() {
    let rules = r#"{ "marker": "[GONE]" }"#;
    let redactor = Redactor::new(rules, &[]).unwrap();
    let bridged = bridge::Redactor::new(rules, &[]).unwrap();
    let texts = json!(TEXTS).to_string();
    let batch = answered(|out, failure| {
        // SAFETY: the batch is lent for the call.
        unsafe {
            lunarlight_redactor_texts(redactor.0.lent(), texts.as_ptr(), texts.len(), out, failure)
        }
    });
    assert_eq!(batch, bridged.texts(&texts));
    let each: Vec<Value> = TEXTS
        .iter()
        .map(|text| serde_json::from_str(&redactor.text(text)).unwrap())
        .collect();
    assert_eq!(
        serde_json::from_str::<Value>(&batch.unwrap()).unwrap(),
        json!(each)
    );
    for refused in ["{", "[1]", r#"{ "texts": [] }"#] {
        let failed = answered(|out, failure| {
            // SAFETY: the batch is lent for the call.
            unsafe {
                lunarlight_redactor_texts(
                    redactor.0.lent(),
                    refused.as_ptr(),
                    refused.len(),
                    out,
                    failure,
                )
            }
        });
        assert_eq!(failed, bridged.texts(refused));
    }
}

#[test]
fn a_redactor_that_is_not_there_is_refused_by_every_call() {
    let text = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_redactor_text(None, b"x".as_ptr(), 1, out, failure) }
    });
    assert_eq!(said(&declined(text)), ("request", "the redactor is null"));
    let texts = called(|out, failure| {
        // SAFETY: the batch is lent for the call.
        unsafe { lunarlight_redactor_texts(None, b"[]".as_ptr(), 2, out, failure) }
    });
    assert_eq!(said(&declined(texts)), ("request", "the redactor is null"));
    let stream = called(|out, failure| lunarlight_redactor_stream(None, None, out, failure));
    assert_eq!(said(&declined(stream)), ("request", "the redactor is null"));
    let unmade = called(|out, failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_redactor_new(NOT_UTF8.as_ptr(), 2, NONE, 0, out, failure) }
    });
    assert_eq!(
        said(&declined(unmade)),
        ("request", "the text is not UTF-8")
    );
    let lost = nowhere(|failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_redactor_new(b"{}".as_ptr(), 2, NONE, 0, None, failure) }
    });
    assert_eq!(said(&lost), ("request", NOWHERE));
    let pushed = called(|out, failure| {
        // SAFETY: the piece is lent for the call.
        unsafe { lunarlight_stream_push(None, ptr::null(), 0, out, failure) }
    });
    assert_eq!(said(&declined(pushed)), ("request", "the stream is null"));
    let finished = called(|out, failure| lunarlight_stream_finish(None, out, failure));
    assert_eq!(said(&declined(finished)), ("request", "the stream is null"));
}

#[test]
fn a_stream_answers_as_the_text_does_wherever_it_is_cut() {
    let redactor = Redactor::new("{}", &[]).unwrap();
    let mut stream = redactor.stream(Some(64));
    let mut said = stream.push(b"Authorization: Bearer abcdefghij");
    said.extend(stream.push(b"klmnop\n"));
    said.extend(stream.finish());
    let whole: Value =
        serde_json::from_str(&redactor.text("Authorization: Bearer abcdefghijklmnop\n")).unwrap();
    assert_eq!(
        String::from_utf8(said).unwrap(),
        whole["text"].as_str().unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(&stream.report()).unwrap(),
        whole["report"]
    );
    let bridged = bridge::Redactor::new("{}", &[]).unwrap();
    for text in TEXTS {
        let through: Vec<Vec<u8>> = redactor.taken(text).iter().map(Secret::expose).collect();
        let taken = bridged.taken(text);
        let here: Vec<&[u8]> = taken.iter().map(Held::expose).collect();
        assert_eq!(through, here);
        assert_eq!(redactor.scan(text), bridged.scan(text));
    }
}

#[test]
fn values_held_alike_are_compared_by_their_shape() {
    let alike = Alike::new(true, &[8], true);
    let bridged = bridge::Alike::new(true, &[8], true);
    for (held, taken) in [
        (r#"["a"]"#, r#"["b"]"#),
        ("[", "[]"),
        (r#"{"id":"0123abcd"}"#, r#"{"id":"89abcdef"}"#),
    ] {
        assert_eq!(
            alike.difference(held, taken),
            bridged.difference(held, taken)
        );
    }
    let askew = [0_u32; 2];
    let refused = called(|out, failure| {
        let askew = askew.as_ptr().wrapping_byte_add(1);
        // SAFETY: a pointer out of line is refused, and never read.
        unsafe { lunarlight_alike_new(false, askew, 1, false, out, failure) }
    });
    assert_eq!(refused.map(drop).unwrap_err().kind, "request");
}

#[test]
fn what_is_learned_is_removed_by_the_redactor_and_found_by_the_gate_it_hands_out() {
    let told = Told::new();
    assert_eq!(told.now(), None);
    told.set(Some(at(1_000)));
    assert_eq!(told.now(), Some(at(1_000)));
    told.set(None);
    assert_eq!(told.now(), None);
    told.set(Some(at(1_000)));
    let learned = Learned::new(r#"{ "marker": "[GONE]" }"#, 4, &[])
        .unwrap()
        .told(&told)
        .unwrap()
        .margin(1)
        .unwrap()
        .retained(60)
        .unwrap();
    learned.keep(&Secret::new(b"hunter2", Some("DB"))).unwrap();
    learned
        .keep_until(&Secret::new(b"swordfish", None), at(2))
        .unwrap();
    let minted = Secret::new(b"tok_abcdef", None);
    learned
        .sent(r#"[{ "plain": "Bearer " }, { "secret": 0 }]"#, &[&minted])
        .unwrap();
    let said: Value = serde_json::from_str(
        &learned
            .redactor()
            .unwrap()
            .text("hunter2 tok_abcdef swordfish"),
    )
    .unwrap();
    assert_eq!(said["text"], "[GONE] [GONE] [GONE]");
    told.set(Some(at(10_000)));
    let said: Value = serde_json::from_str(&learned.redactor().unwrap().text("swordfish")).unwrap();
    assert_eq!(
        said["text"], "swordfish",
        "a value kept until a time is let go after it"
    );
    // A secret that carries its expiry, kept or sent, is held a margin past it.
    let expiring = Secret::new(b"hunter3", None).with_expires(at(10_000));
    learned.keep(&expiring).unwrap();
    let minted = Secret::new(b"tok_ghijkl", None).with_expires(at(10_000));
    learned.sent(r#"[{ "secret": 0 }]"#, &[&minted]).unwrap();
    let text = |learned: &Learned| -> Value {
        serde_json::from_str(&learned.redactor().unwrap().text("hunter3 tok_ghijkl")).unwrap()
    };
    told.set(Some(at(11_000)));
    assert_eq!(text(&learned)["text"], "[GONE] [GONE]");
    told.set(Some(at(11_001)));
    assert_eq!(text(&learned)["text"], "hunter3 tok_ghijkl");
    let gate = learned.gate().unwrap();
    assert!(gate.finds(b"a tok_abcdef") && !gate.finds(b"abc"));
    let bridged = bridge::Gate::new(&[&Held::new(b"hunter2", None)]).unwrap();
    let gate = Gate::new(&[&Secret::new(b"hunter2", None)]).unwrap();
    for text in ["fine", "a hunter2"] {
        assert_eq!(gate.check(text), bridged.check(text));
    }
    let redactor = Redactor::new("{}", &[]).unwrap();
    let bridged_redactor = bridge::Redactor::new("{}", &[]).unwrap();
    assert_eq!(
        gate.redacted(&redactor, "a hunter2"),
        bridged.redacted(&bridged_redactor, "a hunter2")
    );
    let crowded = Learned::new("{}", 4, &[])
        .unwrap()
        .crowded_past(1)
        .unwrap()
        .spelled()
        .unwrap();
    assert_eq!(crowded.crowded(), None);
    assert_eq!(crowded.many(), 1);
    crowded.keep(&Secret::new(b"hunter2", None)).unwrap();
    crowded.keep(&Secret::new(b"swordfish", None)).unwrap();
    assert_eq!(crowded.crowded(), Some(2));
    assert_eq!(crowded.many(), 1);
    assert_eq!(Learned::new("{}", 4, &[]).unwrap().many(), 4096);
}

#[test]
fn a_value_the_rules_know_is_a_handle_the_redactor_is_lent() {
    let rules = r#"{ "known": [0] }"#;
    let known = Secret::new(b"hunter2", Some("DB"));
    let redactor = Redactor::new(rules, &[&known]).unwrap();
    let held = Held::new(b"hunter2", Some("DB"));
    let bridged = bridge::Redactor::new(rules, &[&held]).unwrap();
    assert_eq!(redactor.text("a hunter2"), bridged.text("a hunter2"));
    let said: Value = serde_json::from_str(&redactor.text("a hunter2")).unwrap();
    assert_eq!(said["report"], json!({ "known:DB": 1 }));
    let learned = Learned::new(rules, 4, &[&known]).unwrap();
    let learned = learned.redactor().unwrap();
    assert_eq!(learned.text("a hunter2"), redactor.text("a hunter2"));
    for refused in [
        Redactor::new(rules, &[]).err(),
        Redactor::new(r#"{ "known": [{ "value": "hunter2" }] }"#, &[]).err(),
        Learned::new(rules, 4, &[]).err(),
    ] {
        assert_eq!(refused.unwrap().kind, "request");
    }
}

#[test]
fn how_values_are_held_is_refused_once_one_is_learned() {
    let learned = Learned::new("{}", 4, &[]).unwrap();
    // How many are many is asked of how they are held, and settles nothing.
    assert_eq!(learned.many(), 4096);
    let learned = learned.margin(1).unwrap();
    learned.keep(&Secret::new(b"hunter2", None)).unwrap();
    for refused in [
        learned.told(&Told::new()).err(),
        learned.margin(1).err(),
        learned.retained(1).err(),
        learned.crowded_past(1).err(),
        learned.spelled().err(),
    ] {
        assert_eq!(
            said(&refused.unwrap()),
            (
                "request",
                "how the values are held is set before the first is learned"
            )
        );
    }
}

#[test]
fn a_value_is_replaced_by_its_own_text_and_a_short_one_is_told_of() {
    let rules = r#"{ "known": [0, 1], "shortest_known": 4,
        "replaced": [{ "text": "<gone>", "known": [2] }] }"#;
    let (known, short) = (
        Secret::new(b"hunter2", None),
        Secret::new(b"abc", Some("PIN")),
    );
    let replaced = Secret::new(b"swordfish", None);
    let redactor = Redactor::new(rules, &[&known, &short, &replaced]).unwrap();
    let said: Value = serde_json::from_str(&redactor.text("hunter2 abc swordfish")).unwrap();
    assert_eq!(said["text"], "[REDACTED] abc <gone>");
    assert_eq!(redactor.left_out(), r#"["PIN"]"#);
    let holding = r#"{ "replaced": [{ "text": "<hunter2>", "known": [0] }] }"#;
    assert_eq!(
        Redactor::new(holding, &[&known]).err().unwrap().kind,
        "replacement"
    );
}

#[test]
fn a_value_the_rules_hand_is_a_handle_the_redactor_is_lent() {
    let rules = r#"{ "known": [0], "handed": [1] }"#;
    let known = Secret::new(b"hunter2", None);
    let handed = Secret::new(b"hunter2", None);
    let redactor = Redactor::new(rules, &[&known, &handed]).unwrap();
    let said: Value = serde_json::from_str(&redactor.text("a hunter2, xhunter2")).unwrap();
    assert_eq!(said["text"], "a hunter2, x[REDACTED]");
    assert_eq!(said["report"], json!({ "known": 1 }));
    for refused in [
        Redactor::new(rules, &[&known]).err(),
        Redactor::new(r#"{ "handed": ["hunter2"] }"#, &[]).err(),
        Learned::new(r#"{ "handed": [0] }"#, 4, &[&handed]).err(),
    ] {
        assert_eq!(refused.unwrap().kind, "request");
    }
}

#[test]
fn what_values_learned_are_made_of_is_refused_as_the_bridge_refuses_it() {
    assert_eq!(
        said(&Learned::new("{}", 0, &[]).err().unwrap()),
        ("request", "the shortest value is 0")
    );
    let learned = Learned::new("{}", 4, &[]).unwrap();
    assert_eq!(learned.crowded_past(0).err().unwrap().kind, "request");
    let unreadable = Secret::new(b"\xff", None);
    assert_eq!(learned.keep(&unreadable).unwrap_err().kind, "request");
    let hunter = Secret::new(b"hunter2", None);
    learned.keep_until(&hunter, Instant::LAST).unwrap();
    for past in [-377_705_023_201_001, 253_402_207_201_000, i64::MIN] {
        let told = Told::new();
        told.set(Some(at(0)));
        let set = checked(|failure| lunarlight_told_set_ms(told.0.lent(), past, failure));
        assert_eq!(declined(set).kind, "request");
        assert_eq!(told.now(), None, "a time that is refused is none told");
        let kept = checked(|failure| {
            lunarlight_learned_keep_until_ms(learned.0.lent(), hunter.0.lent(), past, failure)
        });
        assert_eq!(declined(kept).kind, "request");
    }
    assert_eq!(learned.sent("{", &[]).unwrap_err().kind, "request");
    let unhanded = r#"[{ "secret": 0 }]"#;
    assert_eq!(learned.sent(unhanded, &[]).unwrap_err().kind, "request");
    assert_eq!(Gate::new(&[&unreadable]).err().unwrap().kind, "request");
    let kept = checked(|failure| lunarlight_learned_keep(None, hunter.0.lent(), failure));
    assert_eq!(
        said(&declined(kept)),
        ("request", "the learned handle is null")
    );
    let unkept = checked(|failure| lunarlight_learned_keep(learned.0.lent(), None, failure));
    assert_eq!(said(&declined(unkept)), ("request", "the secret is null"));
    let told = called(|out, failure| lunarlight_learned_told(learned.0.lent(), None, out, failure));
    assert_eq!(said(&declined(told)), ("request", "the clock is null"));
    let crowded =
        called(|out, failure| lunarlight_learned_crowded(learned.0.lent(), out, None, failure));
    assert_eq!(said(&declined(crowded)), ("request", NOWHERE));
    let many = called(|_: Option<&mut surface::Out<usize>>, failure| {
        lunarlight_learned_many(learned.0.lent(), None, failure)
    });
    assert_eq!(said(&declined(many)), ("request", NOWHERE));
    let unheld = called(|out, failure| lunarlight_learned_many(None, out, failure));
    assert_eq!(
        said(&declined(unheld)),
        ("request", "the learned handle is null")
    );
    let unmade = called(|out, failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_learned_new(NOT_UTF8.as_ptr(), 2, 4, NONE, 0, out, failure) }
    });
    assert_eq!(
        said(&declined(unmade)),
        ("request", "the text is not UTF-8")
    );
    let set = checked(|failure| lunarlight_told_set_ms(None, 1, failure));
    assert_eq!(said(&declined(set)), ("request", "the clock is null"));
    let set = checked(|failure| lunarlight_told_set_none(None, failure));
    assert_eq!(said(&declined(set)), ("request", "the clock is null"));
    let mut milliseconds = surface::Out::uninit();
    let now =
        called(|out, failure| lunarlight_told_now_ms(None, out, Some(&mut milliseconds), failure));
    assert_eq!(said(&declined(now)), ("request", "the clock is null"));
    let checked_gate = called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_gate_check(None, b"x".as_ptr(), 1, out, failure) }
    });
    assert_eq!(
        said(&declined(checked_gate)),
        ("request", "the gate is null")
    );
}
