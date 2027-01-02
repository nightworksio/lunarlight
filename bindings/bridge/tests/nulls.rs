//! That a rule or a bound a request names as null is refused.
//!
//! A host that has no value where it meant to have one, a token's nonce for
//! one, writes null. Read as a rule that is left out, the check would be off
//! and nobody would hear of it. That each member which may be left out is held
//! to this, but for those named with why, is a rule of `lunarlight-arch`.
#![cfg(all(
    feature = "cassette",
    feature = "cloudevents",
    feature = "egress",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "session",
    feature = "statement",
    feature = "token",
    feature = "trace",
    feature = "webhook-id-token",
    feature = "webhook-sign"
))]

use lunarlight_bridge::secret::Secret;
use lunarlight_bridge::{
    Failure, Instant, Step, cassette, cloudevents, egress, hls, messageformat, openid, problem,
    redact, session, statement, token, trace, webhook,
};
use serde_json::{Value, json};

/// Holds `call` to refusing as a request each of `members` that is null in
/// `request`, which it refuses for no such reason without them.
fn never_null(
    what: &str,
    request: &Value,
    members: &[&str],
    call: impl Fn(&str) -> Result<(), Failure>,
) {
    let kind = |request: &Value| call(&request.to_string()).err().map(|refused| refused.kind);
    assert_ne!(kind(request), Some(Failure::REQUEST), "{what}: {request}");
    for member in members {
        let mut nulled = request.clone();
        if let Some(members) = nulled.as_object_mut() {
            members.insert((*member).to_owned(), Value::Null);
        }
        assert_eq!(kind(&nulled), Some(Failure::REQUEST), "{what}: {member}");
    }
}

/// What `step` came to, where it asks nothing.
fn done<T>(step: Step<T>) -> Result<(), Failure> {
    match step {
        Step::Done(done) => done.map(drop),
        Step::Asks(_) => Ok(()),
    }
}

/// The instant each request names.
fn now() -> Value {
    json!({ "milliseconds": 1_798_329_600_000_i64 })
}

#[test]
fn a_rule_of_a_token_or_a_delivery_is_never_null() {
    let secret = Secret::new(b"hush", None);
    let secrets = [&secret];
    let rules =
        json!({ "token": 0, "issuers": ["https://a.example"], "audiences": ["app"], "now": now() });
    let members = [
        "profile",
        "party",
        "nonce",
        "access_token",
        "code",
        "require_hashes",
        "algorithms",
        "leeway",
        "max_age",
        "lifetime",
        "fewest_rsa_bits",
        "claims",
    ];
    never_null("openid::check", &rules, &members, |request| {
        openid::check(request, &secrets).map(drop)
    });
    never_null("openid::screen", &rules, &members, |request| {
        openid::screen(request, &secrets).map(drop)
    });
    let framed = json!({ "headers": [], "app_id": "app", "channel": "msteams", "now": now() });
    never_null("check_bot_framework", &framed, &["cloud"], |request| {
        webhook::check_bot_framework(request, &secrets).map(drop)
    });
    let pushed = json!({ "headers": [], "jwks": { "keys": [] }, "audience": "a", "email": "e", "now": now() });
    never_null("verify_token", &pushed, &["issuers"], |request| {
        webhook::verify_token(request, &secrets).map(drop)
    });
    let delivery = json!({ "vendor": "github", "keys": [{ "secret": 0 }], "now": now() });
    let members = [
        "scheme",
        "headers",
        "tolerance",
        "most_signatures",
        "method",
        "url",
    ];
    never_null("verify", &delivery, &members, |request| {
        webhook::verify(request, b"", &secrets).map(drop)
    });
    never_null("a key", &json!({ "secret": 0 }), &["id"], |key| {
        let request = format!(r#"{{"vendor":"github","keys":[{key}],"now":{}}}"#, now());
        webhook::verify(&request, b"", &secrets).map(drop)
    });
    let signing = json!({ "vendor": "github", "key": { "secret": 0 }, "at": now() });
    never_null(
        "sign",
        &signing,
        &["scheme", "id", "method", "url"],
        |request| webhook::sign(request, b"", &secrets).map(drop),
    );
    never_null("a signing key", &json!({ "secret": 0 }), &["id"], |key| {
        let request = format!(r#"{{"vendor":"github","key":{key},"at":{}}}"#, now());
        webhook::sign(&request, b"", &secrets).map(drop)
    });
}

#[test]
fn a_rule_of_a_connection_or_a_session_is_never_null() {
    let members = ["outward", "hosts", "special_use", "one_label", "own"];
    never_null("a policy", &json!({}), &members, |policy| {
        egress::Egress::new(policy).map(drop)
    });
    let judge = egress::Egress::new("{}").unwrap();
    let dial = json!({ "host": "192.88.99.10", "port": 443, "tls": true });
    never_null("a dial", &dial, &["held"], |dial| {
        done(judge.dialing(dial, &[]))
    });
    let opened = json!({ "url": "wss://192.88.99.10/" });
    never_null(
        "a handshake",
        &opened,
        &["held", "headers", "cleartext"],
        |opened| done(judge.opening(opened, &[])),
    );
    let judged = json!({ "created": now(), "seen": now(), "now": now() });
    never_null("a session", &judged, &["idle", "absolute"], |judged| {
        session::standing(judged).map(drop)
    });
    let sent = json!({ "origins": ["https://a.example"], "method": "POST" });
    never_null("a request", &sent, &["form"], |sent| {
        session::check(sent, &[]).map(drop)
    });
    let shared = br#"{"kty":"oct","k":"g_Y7VUjF6ChSH7cpdhuVh0WvxisesKpNQpyVXS5d_C8"}"#;
    let (key, presented) = (Secret::new(shared, None), Secret::new(b"none", None));
    let reading = json!({
        "keys": [{ "id": "k1", "jwk": { "secret": 0 } }], "purpose": "invite", "now": now(),
        "token": { "secret": 1 },
    });
    never_null(
        "a token",
        &reading,
        &["leeway", "issuer", "audience", "written"],
        |reading| token::read_token(reading, &[&key, &presented]).map(drop),
    );
    never_null(
        "a token's hash",
        &json!({ "token": { "secret": 1 } }),
        &["written", "hex"],
        |hashed| token::hash(hashed, &[&key, &presented]).map(drop),
    );
}

#[test]
fn a_rule_of_what_is_removed_or_replayed_is_never_null() {
    let members = [
        "marker",
        "named_known",
        "keys",
        "shapes",
        "known",
        "replaced",
        "shortest_known",
        "references",
        "handed",
        "marker_key",
    ];
    never_null("rules", &json!({}), &members, |rules| {
        redact::Redactor::new(rules, &[]).map(drop)
    });
    let shape = json!({ "name": "mine", "pattern": "a+" });
    never_null(
        "a shape",
        &shape,
        &["proof", "checksum"],
        redact::check_shape,
    );
    let text = r#"{"version":1,"exchanges":[]}"#;
    never_null("a cassette's limits", &json!({}), &["bytes"], |limits| {
        cassette::Cassette::read(text, limits).map(drop)
    });
    let held = cassette::Cassette::read(text, "{}").unwrap();
    let members = [
        "rules",
        "knowing",
        "replacing",
        "renumbering",
        "keeping",
        "showing",
        "at_most",
    ];
    never_null("a scrub", &json!({}), &members, |scrub| {
        held.scrubbed(scrub, &[]).map(drop)
    });
    never_null(
        "a replay",
        &json!({}),
        &["matching", "repeating", "in_order", "strays_answered"],
        |rules| cassette::Replay::new(&held, rules)?.finish(),
    );
    never_null(
        "what is matched",
        &json!({}),
        &["paths", "query", "headers"],
        |same| cassette::Replay::new(&held, &format!(r#"{{"matching":{same}}}"#))?.finish(),
    );
}

#[test]
fn a_bound_of_what_is_read_is_never_null() {
    let members = ["bytes", "depth", "extensions", "events"];
    never_null("an event's limits", &json!({}), &members, |limits| {
        cloudevents::received("[]", b"", limits).map(drop)
    });
    let playlist = b"#EXTM3U\n#EXTINF:6,\nseg.ts\n";
    never_null(
        "a playlist",
        &json!({}),
        &["address", "imported", "limits"],
        |options| hls::read(playlist, options, &[]).map(drop),
    );
    never_null(
        "every address of a text",
        &json!({}),
        &["address", "imported", "limits"],
        |options| hls::every(playlist, options, &[]).map(drop),
    );
    never_null(
        "a playlist's limits",
        &json!({}),
        &["bytes", "lines", "expanded"],
        |limits| hls::read(playlist, &format!(r#"{{"limits":{limits}}}"#), &[]).map(drop),
    );
    let message = messageformat::Message::parse("a", "mf2").unwrap();
    never_null(
        "a message",
        &json!({ "locale": "en" }),
        &["isolate"],
        |request| done(message.format(request)),
    );
    never_null(
        "a retry",
        &json!({ "attempts": 3 }),
        &["backoff"],
        |retry| problem::retry(&format!(r#"{{"retry":{retry},"attempt":1}}"#)).map(drop),
    );
    never_null(
        "a statement",
        &json!({ "year": 2026 }),
        &["limits"],
        statement::check_options,
    );
    let redactor = redact::Redactor::new("{}", &[]).unwrap();
    let service = json!({ "service": "notes", "temporality": "delta" });
    never_null(
        "a meter",
        &service,
        &["limits", "scope", "temporality", "resource"],
        |described| trace::Meter::new(described, &redactor, Instant::of(0).unwrap()).map(drop),
    );
    let members = [
        "records",
        "batch",
        "attributes",
        "value",
        "wait_ms",
        "series",
        "bytes",
    ];
    never_null("a meter's limits", &json!({}), &members, |limits| {
        let described = format!(r#"{{"service":"notes","temporality":"delta","limits":{limits}}}"#);
        trace::Meter::new(&described, &redactor, Instant::of(0).unwrap()).map(drop)
    });
}

#[test]
fn a_request_that_states_nothing_is_still_an_object() {
    let refused = |answer: Result<(), Failure>| answer.unwrap_err().kind == Failure::REQUEST;
    let text = r#"{"version":1,"exchanges":[]}"#;
    let held = cassette::Cassette::read(text, "{}").unwrap();
    assert!(refused(cassette::Cassette::read(text, "[]").map(drop)));
    for scrub in ["[]", r#"{"rules":[]}"#] {
        assert!(refused(held.scrubbed(scrub, &[]).map(drop)), "{scrub}");
    }
    let replayed = |rules: &str| cassette::Replay::new(&held, rules)?.finish();
    for rules in ["[]", r#"{"matching":[]}"#] {
        assert!(refused(replayed(rules)), "{rules}");
    }
    assert!(refused(redact::Redactor::new("[]", &[]).map(drop)));
    assert!(refused(messageformat::pseudo("a", "mf2", "[]").map(drop)));
    let redactor = redact::Redactor::new("{}", &[]).unwrap();
    let described = r#"{"service":"notes","temporality":"delta","limits":[]}"#;
    let meter = trace::Meter::new(described, &redactor, Instant::of(0).unwrap());
    assert!(refused(meter.map(drop)));
}
