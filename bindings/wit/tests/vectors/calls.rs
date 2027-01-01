//! What no vector asks of the component: a secret's own calls, the calls of
//! a resource beside its answer, and every question of a port answered both
//! ways.

use serde_json::json;

use crate::caller::nightworksio::lunarlight::{
    carried, cassette, doctor, egress, hls, http, locale, messageformat, openid, problem, redact,
    said, schedule, secret, statement, trace, webhook,
};
use crate::surface;

/// A credential no text the component writes may hold.
const TOKEN: &str = "tok-4f9a-8c21";

/// A collector no vector names.
const COLLECTOR: &str = "https://collector.example/v1/traces";

/// The rules that say nothing, which ship.
fn rules() -> redact::Rules<'static> {
    surface::typed("{}", &[]).unwrap()
}

#[test]
fn a_component_says_which_version_of_each_engine_it_holds() {
    let bridge: Vec<(String, String)> =
        serde_json::from_str::<std::collections::BTreeMap<_, _>>(&lunarlight_bridge::versions())
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(carried::versions().unwrap(), bridge);
}

#[test]
fn a_secret_leaves_through_expose_alone() {
    let held = secret::Secret::new(TOKEN.as_bytes(), Some("api"));
    assert_eq!(held.expose(), TOKEN.as_bytes());
    assert_eq!(held.name().as_deref(), Some("api"));
    let here = lunarlight_bridge::secret::Secret::new(TOKEN.as_bytes(), Some("api"));
    assert_eq!(held.redacted(), here.redacted());
    assert!(!held.redacted().contains(TOKEN));
    assert!(!format!("{held:?}").contains(TOKEN));

    let text = secret::Secret::of_text(TOKEN, None);
    assert_eq!(text.name(), None);
    assert!(text.same(&secret::Secret::of_text(TOKEN, None)));
    assert!(!text.same(&held), "its name is a part of it");
    assert!(!text.same(&secret::Secret::of_text("tok-4f9a-8c22", None)));

    let expiring = held.with_expires(1_000.0);
    assert!(!expiring.same(&held), "when it expires is a part of it");
    assert!(expiring.same(&held.with_expires(1_000.0)));
    let expires = lunarlight_bridge::secret::Secret::new(TOKEN.as_bytes(), Some("api"));
    assert_eq!(
        expiring.redacted(),
        expires.with_expires(1_000.0).redacted()
    );
}

#[test]
fn a_secret_is_bound_to_hosts_and_narrowed_by_more() {
    let free = secret::Secret::of_text(TOKEN, Some("api"));
    assert!(free.bound().is_none());
    let two = ["CDN.example.com".to_owned(), "api.example.com".to_owned()];
    let here = free.bound_to(&two, true).unwrap();
    assert!(!here.same(&free), "its hosts are a part of it");
    let bound = here.bound().unwrap();
    assert_eq!(bound.hosts, ["api.example.com", "cdn.example.com"]);
    assert!(bound.plain);
    let narrowed = here.bound_to(&two[1..], false).unwrap().bound().unwrap();
    assert_eq!(narrowed.hosts, ["api.example.com"]);
    assert!(!narrowed.plain);
    let refused = free.bound_to(&["no host".to_owned()], false).unwrap_err();
    assert_eq!(refused.place, 1);
}

#[test]
fn a_secret_may_be_bytes_that_are_no_text() {
    let held = secret::Secret::new(&[0xff, 0x00], Some("key"));
    assert_eq!(held.expose(), [0xff, 0x00]);
    assert_eq!(held.name().as_deref(), Some("key"));
    let refused = redact::spellings(&held, false).unwrap_err();
    assert!(matches!(refused.kind, redact::Refusal::Request));
}

#[test]
fn hosts_are_read_and_one_that_is_none_is_placed() {
    assert_eq!(
        secret::host("API.example.com").as_deref(),
        Some("api.example.com")
    );
    assert_eq!(secret::host("no host"), None);
    let given = ["api.example.com".to_owned(), "no host".to_owned()];
    let read = secret::hosts(&given[..1]).unwrap();
    assert_eq!(read, ["api.example.com"]);
    let refused = secret::hosts(&given).unwrap_err();
    assert_eq!(refused.place, 2);
    assert_ne!(refused.reason, "");
    assert_ne!(refused.message, "");
}

#[test]
fn the_formats_and_the_options_of_a_statement_are_checked() {
    let formats = surface::written(&statement::formats().unwrap());
    assert_eq!(formats, lunarlight_bridge::statement::formats());
    let options = json!({ "year": 2026, "limits": {} }).to_string();
    let asked: statement::Options = surface::typed(&options, &[]).unwrap();
    statement::check_options(asked).unwrap();
    // A year no calendar has, which the bridge refuses.
    let options = json!({ "year": i64::MAX, "limits": {} }).to_string();
    let asked: statement::Options = surface::typed(&options, &[]).unwrap();
    let refused = lunarlight_bridge::statement::check_options(&options);
    assert_eq!(statement::check_options(asked).is_err(), refused.is_err());
}

#[test]
fn a_redactor_and_a_gate_share_a_secret_with_who_lends_it() {
    let held = secret::Secret::of_text(TOKEN, Some("api"));
    let known = redact::Rules {
        known: vec![&held],
        ..rules()
    };
    let redactor = redact::Redactor::new(&known).unwrap();
    let text = format!("sent {TOKEN}");
    let redacted = redactor.text(&text).unwrap();
    assert!(!redacted.text.contains(TOKEN));
    let gate = redact::Gate::new(&[&held]).unwrap();
    assert!(gate.finds(text.as_bytes()));
    // Each holds the secret itself, so letting go of the handle leaves it.
    drop(held);
    assert!(gate.finds(text.as_bytes()));
    assert_eq!(redactor.text(&text).unwrap().text, redacted.text);
    let refused = gate.check(&text).unwrap_err();
    assert!(matches!(refused.kind, redact::Refusal::Leak));
    assert!(!format!("{refused:?}").contains(TOKEN));
}

#[test]
fn a_shape_is_checked_alone() {
    let shape = |pattern: &str| {
        redact::Shape::Own(redact::OwnShape {
            name: "ticket".to_owned(),
            pattern: pattern.to_owned(),
            proof: None,
            checksum: None,
        })
    };
    redact::check_shape(&shape("tic-[0-9]{8}")).unwrap();
    let refused = redact::check_shape(&shape("(")).unwrap_err();
    assert!(matches!(refused.kind, redact::Refusal::Pattern(fault) if fault.name == "ticket"));
}

#[test]
fn how_values_are_held_is_refused_once_one_is_learned() {
    let learned = redact::Learned::new(&rules(), 4).unwrap();
    let learned = learned.margin(1.0).unwrap().spelled().unwrap();
    let told = redact::Told::new();
    let learned = learned.told(&told).unwrap();
    learned.keep(&secret::Secret::of_text(TOKEN, None)).unwrap();
    for refused in [
        learned.told(&told).err(),
        learned.margin(1.0).err(),
        learned.retained(1.0).err(),
        learned.crowded_past(1).err(),
        learned.spelled().err(),
    ] {
        assert!(matches!(refused.unwrap().kind, redact::Refusal::Request));
    }
}

#[test]
fn a_shape_is_proven_by_one_pattern_or_by_each_of_several() {
    for proof in [
        redact::Proof::One("[0-9]".to_owned()),
        redact::Proof::Every(vec!["[0-9]".to_owned(), "[a-z]".to_owned()]),
    ] {
        let shape = redact::Shape::Own(redact::OwnShape {
            name: "ticket".to_owned(),
            pattern: "tic-[0-9a-z]{4}".to_owned(),
            proof: Some(proof),
            checksum: None,
        });
        let only = redact::Rules {
            shapes: Some(vec![shape]),
            ..rules()
        };
        let redactor = redact::Redactor::new(&only).unwrap();
        assert_eq!(
            redactor.text("tic-a1b2 tic-abcd").unwrap().text,
            "[REDACTED] tic-abcd"
        );
    }
}

#[test]
fn a_text_is_its_redactor_s_marker_or_is_not() {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    assert!(redactor.is_marker("[REDACTED]"));
    assert!(!redactor.is_marker("hunter2"));
}

#[test]
fn the_shapes_that_ship_are_told_by_name() {
    let names = surface::written(&redact::standard().unwrap());
    assert_eq!(names, lunarlight_bridge::redact::standard().unwrap());
}

#[test]
fn a_secret_is_spelled_as_it_is_asked() {
    let value = "a b/\u{fc}?\"~";
    let held = secret::Secret::of_text(value, None);
    for (spelling, name) in [
        (redact::Spelling::Written, "written"),
        (redact::Spelling::Base64, "base64"),
        (redact::Spelling::Base64Unpadded, "base64_unpadded"),
        (redact::Spelling::Base64url, "base64url"),
        (redact::Spelling::Base64urlUnpadded, "base64url_unpadded"),
    ] {
        let here = lunarlight_bridge::secret::Secret::new(value.as_bytes(), None);
        let here = lunarlight_bridge::redact::spelled(name, &here).unwrap();
        let spelled = redact::spelled(spelling, &held).unwrap();
        assert_eq!(spelled.expose(), here.expose(), "{name}");
    }
    // A spelling is made from the value, so it goes where the value may.
    let bound = held
        .bound_to(&["api.example.com".to_owned()], false)
        .unwrap()
        .with_expires(1_800_000_000_000.0);
    let goes = |secret: &secret::Secret| secret.bound().map(|bound| (bound.hosts, bound.plain));
    let spelled = redact::spelled(redact::Spelling::Base64, &bound).unwrap();
    assert!(goes(&spelled).is_some());
    assert_eq!(goes(&spelled), goes(&bound));
    for spelled in redact::spellings(&bound, true).unwrap() {
        assert_eq!(goes(&spelled), goes(&bound));
    }
}

#[test]
fn a_report_is_as_its_one_check_is() {
    for (status, exits) in [
        (doctor::Status::Ok, 0),
        (doctor::Status::Warn, 3),
        (doctor::Status::Fail, 4),
        (doctor::Status::Skip, 0),
    ] {
        let check = doctor::Check {
            id: "a".to_owned(),
            title: "A".to_owned(),
            status,
            what: "w".to_owned(),
            means: Some("m".to_owned()),
            todo: Some("t".to_owned()),
            location: None,
            evidence: Vec::new(),
        };
        let findings = doctor::Findings {
            name: "doctor".to_owned(),
            checks: vec![check],
            extension: None,
        };
        let report = doctor::Report::new(&findings).unwrap();
        assert_eq!(json!(report.status()), json!(status));
        assert_eq!(report.exit_code(3, 4), exits);
    }
}

#[test]
fn what_was_learned_makes_a_gate() {
    let learned = redact::Learned::new(&rules(), 8).unwrap();
    assert_eq!((learned.many(), learned.crowded()), (4096, None));
    learned.keep(&secret::Secret::of_text(TOKEN, None)).unwrap();
    assert!(learned.gate().unwrap().finds(TOKEN.as_bytes()));
}

/// A cassette that is recorded: what was sent and what the host's client
/// was answered.
fn recorded(answer: Result<&cassette::Response, &cassette::Unanswered>) -> cassette::Cassette {
    let told = redact::Told::new();
    told.set(1_000.0);
    let scrub: cassette::Scrub<'_> = surface::typed(r#"{ "rules": {} }"#, &[]).unwrap();
    let recorder = cassette::Recorder::new(&scrub, false, false, &told).unwrap();
    let held = secret::Secret::of_text(TOKEN, None);
    let request = cassette::Request {
        method: "GET".to_owned(),
        url: secret::Text::Plain("https://api.example.com/orders".to_owned()),
        headers: vec![(
            "authorization".to_owned(),
            secret::Text::Pieces(vec![
                secret::Piece::Plain("Bearer ".to_owned()),
                secret::Piece::Secret(&held),
            ]),
        )],
        body: None,
        sealed: false,
    };
    let cassette::Sending::Asks(sent) = recorder.send(&request) else {
        panic!("a recorder asks the host's client");
    };
    let cassette::Sending::Done(done) = cassette::Sent::answer(sent, answer) else {
        panic!("one answer settles a send");
    };
    match (answer, done) {
        (Ok(given), Ok(response)) => assert_eq!(response.status, given.status),
        (Err(why), Err(failure)) => assert!(
            matches!(failure.kind, cassette::SendRefusal::Unanswered(said) if said == *why),
            "{failure:?}"
        ),
        (_, done) => panic!("{done:?} is no answer of the client's"),
    }
    recorder.cassette().unwrap()
}

#[test]
fn a_send_is_recorded_without_its_credential() {
    let response = cassette::Response {
        status: 200,
        headers: Vec::new(),
        body: Some(b"[]".to_vec()),
    };
    let cassette = recorded(Ok(&response));
    let written = cassette.written().unwrap();
    assert!(!written.contains(TOKEN));
    let held = cassette.exchanges().unwrap().exchanges;
    assert_eq!(held.len(), 1);
    assert!(matches!(&held[0].outcome, cassette::Outcome::Response(kept) if kept.status == 200));
}

#[test]
fn a_request_a_cassette_holds_none_of_is_refused_as_one() {
    let cassette = recorded(Err(&cassette::Unanswered::Unconnected));
    let rules: cassette::Replaying = surface::typed(r#"{ "matching": {} }"#, &[]).unwrap();
    let replay = cassette::Replay::new(&cassette, &rules).unwrap();
    let request = cassette::Request {
        method: "TRACE".to_owned(),
        url: secret::Text::Plain("https://api.example.com/orders".to_owned()),
        headers: Vec::new(),
        body: None,
        sealed: false,
    };
    let refused = replay.send(&request).unwrap_err();
    assert!(matches!(refused.kind, cassette::SendRefusal::Request));
    // It asked for nothing, so what was recorded is still to be asked for.
    let strayed = replay.finish().unwrap_err();
    assert!(matches!(strayed.kind, cassette::Refusal::Strayed(_)));
}

#[test]
fn a_credential_that_is_left_is_told_by_its_places() {
    // The path of its one request writes the value in hexadecimal digits.
    let vector = include_str!(
        "../../../../vectors/cassette/scrub/a-known-secret-the-path-writes-otherwise.json"
    );
    let vector: serde_json::Value = serde_json::from_str(vector).unwrap();
    let given = &vector["input"];
    let value = given["scrub"]["knowing"][0].as_str().unwrap();
    let held = secret::Secret::of_text(value, None);
    let shipped: cassette::Scrub<'_> = surface::typed(r#"{ "rules": {} }"#, &[]).unwrap();
    let scrub = cassette::Scrub {
        knowing: vec![&held],
        ..shipped
    };
    let cassette = cassette::Cassette::read(&given["cassette"].to_string(), None).unwrap();
    let refused = cassette.scrubbed(&scrub).unwrap_err();
    assert!(!format!("{refused:?}").contains(value));
    assert!(matches!(refused.kind, cassette::Refusal::Leak(places) if !places.is_empty()));
}

#[test]
fn a_send_that_fails_is_recorded_as_its_failure() {
    let cassette = recorded(Err(&cassette::Unanswered::Unconnected));
    let held = cassette.exchanges().unwrap().exchanges;
    assert!(matches!(
        held[0].outcome,
        cassette::Outcome::Failure(cassette::Unanswered::Unconnected)
    ));
}

#[test]
fn a_lookup_that_fails_refuses_a_dial() {
    let policy: egress::Rules = surface::typed(
        r#"{ "outward": "only", "special_use": "refused", "one_label": [], "own": [] }"#,
        &[],
    )
    .unwrap();
    let policy = egress::Policy::new(&policy).unwrap();
    let dial = egress::Dial {
        host: "api.out-there".to_owned(),
        port: 443,
        tls: true,
        cleartext: false,
        held: None,
    };
    let egress::Dialing::Asks(lookup) = policy.dialing(&dial, &[]) else {
        panic!("a name is looked up");
    };
    assert_eq!(lookup.host(), "api.out-there");
    let egress::Dialing::Done(done) = egress::DialingLookup::answer(lookup, Err("unresolved"))
    else {
        panic!("one answer settles a dial");
    };
    assert!(matches!(
        done.unwrap_err().kind,
        egress::Refusal::Unresolved
    ));
    // The second of the secrets it writes may not go there.
    let free = secret::Secret::of_text(TOKEN, None);
    let elsewhere = secret::Secret::of_text(TOKEN, Some("api"))
        .bound_to(&["cdn.example.org".to_owned()], false)
        .unwrap();
    let egress::Dialing::Done(done) = policy.dialing(&dial, &[&free, &elsewhere]) else {
        panic!("no name is looked up for it");
    };
    let refused = done.unwrap_err();
    assert!(!refused.message.contains(TOKEN));
    let egress::Refusal::Misdirected(misdirected) = refused.kind else {
        panic!("{} is no secret's refusal", refused.message);
    };
    assert_eq!(misdirected.reason, "unlisted");
    assert_eq!(misdirected.secret.as_deref(), Some("api"));
    assert_eq!(misdirected.host.as_deref(), Some("api.out-there"));
}

/// A delivery of a scheme of the test's own, whose token is its proof.
fn delivered() -> webhook::Verified {
    let held = secret::Secret::of_text(TOKEN, None);
    let delivery = webhook::Delivery {
        sender: webhook::Sender::Scheme(webhook::Scheme::Token(webhook::TokenScheme {
            header: "x-token".to_owned(),
        })),
        headers: vec![(
            "x-token".to_owned(),
            secret::Text::Pieces(vec![secret::Piece::Secret(&held)]),
        )],
        keys: vec![webhook::Key {
            secret: &held,
            id: None,
        }],
        now: "2026-03-01T12:00:00Z".to_owned(),
        tolerance: None,
        most_signatures: None,
        target: None,
    };
    webhook::verify(&delivery, b"{}").unwrap()
}

#[test]
fn a_delivery_with_no_id_is_neither_kept_nor_released() {
    let verified = delivered();
    let proven = verified.proven().unwrap();
    assert!(matches!(proven.proof, webhook::Proof::Presented));
    assert_eq!(proven.id, None);
    // The SHA-256 of `{}`, the body it was checked with.
    let digest = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";
    assert_eq!(proven.digest.as_deref(), Some(digest));
    // Nothing tells one from the next, so neither asks the store.
    let webhook::Once::Done(Err(refused)) = verified.once("2026-03-02T12:00:00Z") else {
        panic!("there is no id to ask of");
    };
    assert!(matches!(refused.kind, webhook::Refusal::Unidentified));
    assert!(matches!(verified.release(), webhook::Release::Done(_)));
}

/// A delivery signed with a key of its own and verified with it, which
/// carries an id.
fn signed() -> webhook::Verified {
    let vendor = || webhook::Sender::Vendor("standard_webhooks".to_owned());
    let held = secret::Secret::of_text(&format!("whsec_{}", "YWFh".repeat(8)), None);
    let at = "2026-03-01T12:00:00Z".to_owned();
    let signing = webhook::Signing {
        sender: vendor(),
        key: webhook::SendingKey::Secret(&held),
        key_id: None,
        at: at.clone(),
        id: Some("msg_1".to_owned()),
        target: None,
    };
    let headers = webhook::sign(&signing, b"{}").unwrap();
    let delivery = webhook::Delivery {
        sender: vendor(),
        headers: headers
            .into_iter()
            .map(|(name, value)| (name, secret::Text::Plain(value)))
            .collect(),
        keys: vec![webhook::Key {
            secret: &held,
            id: None,
        }],
        now: at,
        tolerance: None,
        most_signatures: None,
        target: None,
    };
    webhook::verify(&delivery, b"{}").unwrap()
}

/// What accepting `verified` once comes to where the store answers `kept`.
fn kept(
    verified: &webhook::Verified,
    kept: Result<bool, &str>,
) -> Result<webhook::Verified, webhook::Failure> {
    let webhook::Once::Asks(insertion) = verified.once("2026-03-02T12:00:00Z") else {
        panic!("the store is asked of an id");
    };
    assert_eq!(Some(insertion.id()), verified.proven().unwrap().id);
    assert_eq!(insertion.until(), "2026-03-02T12:00:00Z");
    match webhook::Insertion::answer(insertion, kept) {
        webhook::Once::Done(done) => done,
        webhook::Once::Asks(_) => panic!("one answer settles it"),
    }
}

#[test]
fn a_delivery_is_kept_once_and_forgotten() {
    let verified = signed();
    assert!(matches!(
        verified.proven().unwrap().proof,
        webhook::Proof::Signed
    ));
    let accepted = kept(&verified, Ok(true)).unwrap();
    let replayed = kept(&accepted, Ok(false)).unwrap_err();
    assert!(matches!(replayed.kind, webhook::Refusal::Replayed));
    let unkept = kept(&accepted, Err("down")).unwrap_err();
    // What the store said is the host's to log, and is not told on.
    assert!(!format!("{unkept:?}").contains("down"));
    assert!(matches!(unkept.kind, webhook::Refusal::Unkept(why) if !why.is_empty()));

    for (answer, forgotten) in [(Ok(()), true), (Err("down"), false)] {
        let webhook::Release::Asks(removal) = accepted.release() else {
            panic!("the store is asked to forget an id");
        };
        assert_eq!(Some(removal.id()), accepted.proven().unwrap().id);
        let webhook::Release::Done(done) = webhook::Removal::answer(removal, answer) else {
            panic!("one answer settles it");
        };
        assert_eq!(done.is_ok(), forgotten);
    }
}

/// The vector of a token signed with Ed25519, its seams removed. A vector
/// writes no credential whole, so a scanner reads none in it.
fn ed25519() -> serde_json::Value {
    let vector = include_str!("../../../../vectors/openid/check/accepted-with-ed25519.json");
    let vector: serde_json::Value = serde_json::from_str(&vector.replace("<>", "")).unwrap();
    vector["input"].clone()
}

#[test]
fn an_id_token_says_who_it_is_of() {
    let given = ed25519();
    let held = secret::Secret::of_text(given["token"].as_str().unwrap(), None);
    let mut rules = given.clone();
    rules["profile"] = json!("id_token");
    let rules: openid::Rules<'_> = surface::typed(&rules.to_string(), &[]).unwrap();
    let token = openid::check(&held, &given["jwks"].to_string(), &rules).unwrap();
    assert_eq!(
        token.issuer().unwrap(),
        given["issuers"][0].as_str().unwrap()
    );
    assert_eq!(
        token.subject().unwrap().as_deref(),
        Some("repo:org/plugin:ref:refs/heads/main")
    );
    assert_eq!(token.claim("repository").as_deref(), Some("org/plugin"));
    assert_eq!(token.claim("nothing"), None);
    assert_eq!(
        token.id(),
        "openid:77ab68480ce6190f65d4e5714515cd6e57822e537f22cf1daaa2927af0380458"
    );
    assert_eq!(token.until(), "2027-01-15T08:06:00Z");
    // Taken once, it is a delivery presented under `openid`.
    let proven = webhook::id_token_verified(&token).proven().unwrap();
    assert!(matches!(proven.proof, webhook::Proof::Presented));
    assert_eq!(proven.id, Some(token.id()));
    assert_eq!(proven.until, Some(token.until()));

    // Keys nested past what JSON is read to are refused, and end no instance.
    for jwks in ["no JSON", "[".repeat(1_000_000).as_str()] {
        let refused = openid::check(&held, jwks, &rules).unwrap_err();
        assert!(matches!(refused.kind, openid::Refusal::Request));
    }

    // Of two patterns of one claim neither is passed over.
    let mut twice = rules;
    for pattern in ["org/*", "other/*"] {
        let claim = ("repository".to_owned(), pattern.to_owned());
        twice.claims.push(claim);
    }
    let refused = openid::check(&held, &given["jwks"].to_string(), &twice).unwrap_err();
    assert!(matches!(refused.kind, openid::Refusal::Request));
}

#[test]
fn a_refusal_names_what_it_is_about_and_which_time() {
    let given = ed25519();
    let held = secret::Secret::of_text(given["token"].as_str().unwrap(), None);
    let mut rules = given.clone();
    rules["profile"] = json!("id_token");
    rules["now"] = json!("2027-01-15T08:06:01Z");
    let late: openid::Rules<'_> = surface::typed(&rules.to_string(), &[]).unwrap();
    let refused = openid::check(&held, &given["jwks"].to_string(), &late).unwrap_err();
    assert!(matches!(
        refused.kind,
        openid::Refusal::OutsideTolerance(openid::Timing::Expired)
    ));
    let told = refused.said.unwrap();
    assert_eq!(told.messages[0].id, "openid.refused.outside_tolerance");
    rules["now"] = given["now"].clone();
    rules["claims"] = json!({ "repository": "other/*" });
    let claimed: openid::Rules<'_> = surface::typed(&rules.to_string(), &[]).unwrap();
    let refused = openid::check(&held, &given["jwks"].to_string(), &claimed).unwrap_err();
    assert!(matches!(refused.kind, openid::Refusal::WrongClaim(claim) if claim == "repository"));
}

#[test]
fn the_algorithms_a_token_is_checked_with_are_told() {
    assert!(openid::is_algorithm("ES256"));
    assert!(!openid::is_algorithm("HS256"));
}

#[test]
fn the_vendors_there_is_a_scheme_for_are_told() {
    let vendors = surface::written(&webhook::vendors().unwrap());
    assert_eq!(vendors, lunarlight_bridge::webhook::vendors());
}

#[test]
fn an_issuer_s_keys_are_checked_before_they_are_kept() {
    let jwks = ed25519()["jwks"].to_string();
    webhook::check_jwks(jwks.as_bytes()).unwrap();
    webhook::check_jwks(b"no JSON").unwrap_err();
}

#[test]
fn an_issuer_s_keys_reach_the_engine_as_they_are_published() {
    let pushed = webhook::Pushed {
        headers: Vec::new(),
        jwks: "null".to_owned(),
        audience: "https://acme.example/push".to_owned(),
        email: "push@acme.example".to_owned(),
        issuers: None,
        now: "2026-03-01T12:00:00Z".to_owned(),
    };
    let refused = webhook::verify_token(&pushed).unwrap_err();
    assert!(matches!(refused.kind, webhook::Refusal::UnusableKey));
}

#[test]
fn a_bot_s_keys_are_read_as_an_issuer_s_are() {
    let checked = |jwks: &str| {
        webhook::check_bot_framework(&webhook::Activity {
            headers: Vec::new(),
            jwks: jwks.to_owned(),
            cloud: webhook::Cloud::Public,
            app_id: "b07f0000-1111-2222-3333-444455556666".to_owned(),
            channel: "msteams".to_owned(),
            now: "2026-03-01T12:00:00Z".to_owned(),
        })
        .unwrap_err()
        .kind
    };
    // Keys nested past what JSON is read to are refused, and end no instance.
    for jwks in ["no JSON", "[".repeat(1_000_000).as_str()] {
        assert!(matches!(checked(jwks), webhook::Refusal::Request));
    }
    assert!(matches!(checked("null"), webhook::Refusal::UnusableKey));
}

#[test]
fn a_bound_that_is_no_finite_number_is_refused_and_not_left_out() {
    for bound in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for (tolerance, most_signatures) in [(Some(bound), None), (None, Some(bound))] {
            let delivery = webhook::Delivery {
                sender: webhook::Sender::Vendor("standard_webhooks".to_owned()),
                headers: Vec::new(),
                keys: Vec::new(),
                now: "2026-03-01T12:00:00Z".to_owned(),
                tolerance,
                most_signatures,
                target: None,
            };
            let refused = webhook::verify(&delivery, b"{}").unwrap_err();
            assert!(matches!(refused.kind, webhook::Refusal::Request));
        }
    }
}

/// What a message comes to whose function answers a value with `options`.
fn resolved_with(
    options: Vec<messageformat::ValueOption>,
) -> Result<messageformat::Formatted, messageformat::Failure> {
    let text = "{$n :test:function}";
    let message = messageformat::Message::parse(text, messageformat::Syntax::Mf2).unwrap();
    let writing = messageformat::Writing {
        locale: "en".to_owned(),
        isolate: Some(false),
        arguments: vec![("n".to_owned(), messageformat::Value::Text("a".to_owned()))],
        functions: vec!["test:function".to_owned()],
    };
    let messageformat::Formatting::Asks(question) = message.format(&writing) else {
        panic!("the function is the application's");
    };
    let answer = messageformat::Answer::Resolved(messageformat::Resolved {
        value: messageformat::Value::Text("a".to_owned()),
        options,
        text: Ok("written".to_owned()),
        direction: None,
        selects: false,
        errors: Vec::new(),
    });
    match messageformat::Question::answer(question, &answer) {
        messageformat::Formatting::Done(done) => done,
        messageformat::Formatting::Asks(_) => panic!("one answer writes it"),
    }
}

#[test]
fn options_that_cannot_be_read_are_refused_and_end_no_instance() {
    let option = |within| messageformat::ValueOption {
        name: "of".to_owned(),
        value: messageformat::Value::Text("a".to_owned()),
        within,
    };
    let written = resolved_with(vec![option(None), option(Some(0))]).unwrap();
    assert_eq!(written.text, "written");
    // One within the one before it, a hundred thousand deep.
    let deep = std::iter::once(None).chain((0..100_000).map(Some));
    for options in [
        deep.map(option).collect(),
        vec![option(None), option(None)],
        vec![option(Some(0))],
        vec![option(Some(1)), option(None)],
    ] {
        let refused = resolved_with(options).unwrap_err();
        assert!(matches!(refused.kind, messageformat::Refusal::Request));
    }
    // The bridge judges what is as deep as it may be, and nothing deeper.
    let too_deep = |many: u32| {
        let options = std::iter::once(None).chain((0..many).map(Some));
        let refused = resolved_with(options.map(option).collect()).err();
        refused.is_some_and(|refused| refused.message.contains("deeper than they are read"))
    };
    assert!(!too_deep(128));
    assert!(too_deep(129));
}

#[test]
fn a_chain_of_more_problems_than_are_read_is_refused() {
    let problem = || problem::Problem {
        declared: problem::Declared {
            code: "ACME_E0001".to_owned(),
            status: 409,
            title: "Shipped".to_owned(),
            docs: "The order is on its way.".to_owned(),
            severity: problem::Severity::Error,
            exit: None,
            means: None,
        },
        index: "https://acme.example/errors".to_owned(),
        what: "Order 7 shipped.".to_owned(),
        means: "It cannot be changed.".to_owned(),
        todo: "Send it back.".to_owned(),
        detail: None,
        retry_after_ms: None,
        state: problem::State::Actionable,
        todo_at: None,
        remedies: Vec::new(),
        steps: Vec::new(),
        marking_detail: false,
        members: Vec::new(),
    };
    let chain = |many: usize| -> Vec<problem::Problem> {
        std::iter::repeat_with(problem).take(many).collect()
    };
    let written = problem::document(&chain(2)).unwrap();
    assert!(written.document.starts_with('{') && written.document.ends_with('}'));
    let too_long = |many: usize| {
        let refused = problem::document(&chain(many)).err();
        refused.is_some_and(|refused| refused.message.contains("more problems than are read"))
    };
    assert!(!too_long(128));
    assert!(too_long(129));
    let refused = problem::document(&chain(10_000)).unwrap_err();
    assert!(matches!(refused.kind, problem::Refusal::Request));
    let refused = problem::folded(&[chain(1), chain(10_000)]).unwrap_err();
    assert!(matches!(refused.kind, problem::Refusal::Request));
}

/// A collector whose header is a secret.
fn collector() -> trace::Endpoint {
    let held = secret::Secret::of_text(TOKEN, None);
    let endpoint = trace::Endpoint::new(
        trace::Encoding::Json,
        &secret::Text::Plain(COLLECTOR.to_owned()),
        &[("authorization".to_owned(), &held)],
    )
    .unwrap();
    assert_eq!(endpoint.host(), "collector.example");
    endpoint
}

/// A service that says no more than its name.
fn service() -> trace::Service {
    surface::typed(r#"{ "service": "s", "resource": [], "limits": {} }"#, &[]).unwrap()
}

/// A tracer of the collector.
fn tracer() -> trace::Tracer {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    trace::Tracer::new(&service(), false, &collector(), &redactor).unwrap()
}

/// A span begun and ended, and taken as a batch.
fn exported(tracer: &trace::Tracer) -> trace::Batch {
    let begun = trace::Begun {
        name: "work".to_owned(),
        kind: trace::SpanKind::Internal,
        parent: None,
    };
    assert_eq!(tracer.pending(), 0);
    let span = tracer.begin(&begun, &[1; 24], 0.0).unwrap().unwrap();
    assert!(span.is_recording());
    span.name("worked");
    span.end(1.0);
    assert!(!span.is_recording());
    assert_eq!(tracer.pending(), 1);
    assert!(!tracer.due(1.0), "it has not waited");
    assert!(tracer.due(1e12));
    tracer.take().unwrap()
}

#[test]
fn a_batch_lends_its_credential_as_a_handle() {
    let batch = exported(&tracer());
    assert!(matches!(batch.signal(), trace::Signal::Traces));
    assert_eq!(batch.records(), 1);
    assert_eq!(batch.host(), "collector.example");
    let body = String::from_utf8(batch.body()).unwrap();
    assert!(body.contains("worked"));
    let request = batch.request().unwrap();
    assert_eq!(request.method, "POST");
    // The whole address is a secret, however it was handed over.
    let secret::AnsweredText::Pieces(address) = &request.url else {
        panic!("the address is written plain");
    };
    assert!(
        matches!(&address[..], [secret::AnsweredPiece::Secret(held)] if held.expose() == COLLECTOR.as_bytes())
    );
    assert!(!format!("{request:?}").contains(TOKEN));
    let lent = request.headers.iter().find_map(|(name, text)| match text {
        secret::AnsweredText::Pieces(pieces) if name == "authorization" => pieces.first(),
        _ => None,
    });
    assert!(
        matches!(lent, Some(secret::AnsweredPiece::Secret(held)) if held.expose() == TOKEN.as_bytes())
    );
}

#[test]
fn records_wait_until_they_are_due_and_are_taken_as_logs() {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    let logger = trace::Logger::new(&service(), &collector(), &redactor).unwrap();
    assert_eq!(logger.pending(), 0);
    let emitted = trace::Emitted {
        severity: trace::Severity::Info,
        body: "sent".to_owned(),
        attributes: Vec::new(),
        context: None,
    };
    for _ in 0..2 {
        logger.emit(&emitted, 0.0).unwrap();
    }
    assert_eq!(logger.pending(), 2);
    assert!(!logger.due(0.0), "none of them has waited");
    assert!(logger.due(1e12));
    let batch = logger.take().unwrap();
    assert!(matches!(batch.signal(), trace::Signal::Logs));
    assert_eq!((batch.records(), logger.pending()), (2, 0));
    assert_eq!(logger.counts().unwrap().ended, 2);
}

#[test]
fn what_was_counted_is_taken_as_metrics() {
    let redactor = redact::Redactor::new(&rules()).unwrap();
    let cumulative = trace::Temporality::Cumulative;
    let meter = trace::Meter::new(&service(), cumulative, &redactor, 0.0).unwrap();
    let counter = meter.counter("sent", "", "");
    counter.add(1, &[]).unwrap();
    let batch = meter.take(&collector(), 1.0).unwrap();
    assert!(matches!(batch.signal(), trace::Signal::Metrics));
}

#[test]
fn an_export_the_collector_refuses_says_what_was_lost() {
    let tracer = tracer();
    let batch = exported(&tracer);
    let refused = trace::Response {
        status: 400,
        headers: Vec::new(),
        body: Vec::new(),
    };
    let failure = tracer.settle(batch.records(), Ok(&refused)).unwrap_err();
    let trace::ExportRefusal::Refused(lost) = failure.kind else {
        panic!("{failure:?} is no refusal of the collector's");
    };
    assert_eq!(
        (lost.records, lost.status, lost.may_pass),
        (1, Some(400), false)
    );
    let batch = exported(&tracer);
    let failure = tracer.settle(batch.records(), Err(&trace::Unanswered::TimedOut));
    assert!(matches!(
        failure.unwrap_err().kind,
        trace::ExportRefusal::Unanswered(lost) if lost.may_pass
    ));
    let counts = tracer.counts().unwrap();
    assert_eq!((counts.ended, counts.failed), (2, 2));
}

#[test]
fn a_context_is_carried_on() {
    let context = trace::Handed {
        traceparent: "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_owned(),
        tracestate: "a=1".to_owned(),
        remote: true,
    };
    let headers = trace::carried(&context).unwrap();
    let read = trace::received(&headers).unwrap().unwrap();
    assert_eq!(read.traceparent, context.traceparent);
    let again = tracer().carried_on(&headers).unwrap().unwrap();
    assert_eq!(again.span_id, "b7ad6b7169203331");
}

#[test]
fn a_signed_address_is_lent_and_replaced() {
    let base = secret::Secret::of_text("https://media.example/show/main.m3u8?sig=4f9a", None);
    let reading = || hls::Reading {
        address: Some(secret::Text::Pieces(vec![secret::Piece::Secret(&base)])),
        imported: None,
        limits: hls::Limits {
            bytes: None,
            lines: None,
            expanded: None,
        },
    };
    let playlist = b"#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4,\na.ts\n#EXTINF:4,\nb.ts\n";
    let read = hls::read(playlist, &reading()).unwrap();
    let resolved = read
        .addresses
        .iter()
        .map(|address| address.resolved.as_deref());
    let expected = ["a.ts", "b.ts"].map(|name| format!("https://media.example/show/{name}"));
    assert!(resolved.eq(expected.iter().map(|address| Some(address.as_str()))));

    // The place of a secret in what replaces is after those of the reading.
    let signed = secret::Secret::of_text("b.ts?sig=8c21", None);
    let replace = [
        None,
        Some(secret::Text::Pieces(vec![secret::Piece::Secret(&signed)])),
    ];
    let written = hls::rewrite(playlist, &reading(), &replace).unwrap();
    assert!(written.ends_with("a.ts\n#EXTINF:4,\nb.ts?sig=8c21\n"));
    let refused = hls::rewrite(playlist, &reading(), &replace[..1]).unwrap_err();
    assert!(matches!(refused.kind, hls::Refusal::Request));
}

#[test]
fn a_position_past_what_a_double_holds_crosses_whole() {
    let last = u64::MAX - 1;
    let ranges = [http::ByteRange::Span(http::Span { first: 0, last })];
    let written = http::write_range(&ranges).unwrap();
    assert_eq!(written, format!("bytes=0-{last}"));
    let read = http::read_content_range(&format!("bytes 0-{last}/*")).unwrap();
    assert_eq!((read.last, read.complete), (Some(last), None));
}

#[test]
fn a_zone_is_read_from_its_file() {
    let refused = schedule::Zone::tzif(b"no file").unwrap_err();
    assert!(matches!(refused.kind, schedule::Refusal::Request));
    // The least file there is: version 1, and one type of local time, UTC.
    let mut utc = b"TZif".to_vec();
    utc.extend([0; 16]);
    for count in [0_u32, 0, 0, 0, 1, 4] {
        utc.extend(count.to_be_bytes());
    }
    utc.extend([0, 0, 0, 0, 0, 0]);
    utc.extend(*b"UTC\0");
    let zone = schedule::Zone::tzif(&utc).unwrap();
    let fires = zone.fires("0 12 * * *", "2026-03-01T00:00:00Z", 1).unwrap();
    assert_eq!(fires, ["2026-03-01T12:00:00Z"]);
}

#[test]
fn a_failure_says_its_message_by_id_and_withholds_what_is_private() {
    let refused = locale::Tag::parse(b"en-$").unwrap_err();
    let said = refused.said.unwrap();
    assert_eq!(said.messages.len(), 1);
    let malformed = &said.messages[0];
    assert_eq!(malformed.id, "locale.tag.malformed");
    assert_eq!(malformed.arguments.len(), 1);
    assert_eq!(malformed.arguments[0].name, "subtag");
    assert!(
        malformed.arguments[0].value.is_none(),
        "the subtag is private"
    );
}

#[test]
fn a_message_given_another_names_it_by_its_place_among_those_said() {
    let refused =
        messageformat::Message::parse("Hello {$name", messageformat::Syntax::Mf2).unwrap_err();
    let told = refused.said.unwrap();
    let at = &told.messages[0];
    assert_eq!(at.id, "lines.on_line");
    let argument = |name: &str| {
        let given = at.arguments.iter().find(|given| given.name == name);
        given.and_then(|given| given.value.clone())
    };
    assert!(matches!(argument("line"), Some(said::Value::Whole(1))));
    let Some(said::Value::Message(place)) = argument("fault") else {
        panic!("what is wrong is a message of its own");
    };
    let place = usize::try_from(place).unwrap();
    assert_eq!(told.messages[place].id, "messageformat.kind.syntax_error");
}
