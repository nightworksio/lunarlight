use std::task::Poll;

use serde_json::{Value, json};

use super::*;
use crate::testing::{asked, done};

const TOKEN: &[u8] = b"tok-9f8e7d6c5b4a";

/// A cassette of one exchange: `GET https://api.example/v1/notes/7`,
/// answered with a note.
fn one() -> Cassette {
    let file = json!({
        "version": 1,
        "recorded_at": "2026-12-14T09:00:00Z",
        "exchanges": [{
            "request": {
                "method": "GET",
                "url": "https://api.example/v1/notes/7",
                "headers": ["accept: application/json"],
                "body": { "text": [] },
            },
            "response": {
                "status": 200,
                "headers": ["content-type: application/json", "x-request-id: r-7"],
                "body": { "text": ["{\"id\":7}"] },
            },
        }],
    });
    Cassette::read(&file.to_string(), "{}").unwrap()
}

fn sent(url: &str) -> String {
    json!({ "method": "GET", "url": url, "headers": [] }).to_string()
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_cassette_is_read_and_written_again() {
    let cassette = one();
    let held = parsed(&cassette.exchanges());
    assert_eq!(held["recorded_at"], "2026-12-14T09:00:00Z");
    let exchange = &held["exchanges"][0];
    assert_eq!(exchange["request"]["url"], "https://api.example/v1/notes/7");
    assert_eq!(
        exchange["request"]["body"],
        json!({ "text": "", "scrubbed": false })
    );
    assert_eq!(exchange["response"]["status"], 200);
    assert_eq!(exchange["latency_ms"], Value::Null);
    let again = Cassette::read(&cassette.written().unwrap(), "{}").unwrap();
    assert_eq!(again.exchanges(), cassette.exchanges());
    assert!(format!("{cassette:?}").contains("Cassette"));
}

#[test]
fn a_body_that_is_no_text_is_held_in_base64_and_one_left_out_says_why() {
    assert_eq!(
        held(&Body::new(vec![0xff, 0])),
        json!({ "base64": "/wA=", "scrubbed": false })
    );
    assert_eq!(
        held(&Body::Omitted(lunarlight_cassette::OmittedKind::Secret)),
        json!({ "omitted": "secret" })
    );
    let failed = json!({
        "version": 1,
        "exchanges": [{
            "request": { "method": "GET", "url": "https://api.example/", "headers": [],
                         "body": { "text": [] } },
            "failure": "timed_out",
        }],
    });
    let failed = Cassette::read(&failed.to_string(), "{}").unwrap();
    let recorded = parsed(&failed.exchanges());
    assert_eq!(recorded["exchanges"][0]["failure"], "timed_out");
}

#[test]
fn why_no_connection_was_made_is_in_the_detail_where_the_cassette_says() {
    let one = |why: Option<&str>| {
        let mut failed = json!({
            "request": { "method": "GET", "url": "https://api.example/", "headers": [],
                         "body": { "text": [] } },
            "failure": "unconnected",
        });
        if let Some(why) = why {
            failed["unconnected"] = why.into();
        }
        failed
    };
    let file = json!({ "version": 1, "exchanges": [one(Some("untrusted")), one(None)] });
    let cassette = Cassette::read(&file.to_string(), "{}").unwrap();
    let replay = Replay::new(&cassette, "{}").unwrap();
    let request = json!({ "method": "GET", "url": "https://api.example/" }).to_string();
    for told in [Some("untrusted"), None] {
        let refused = replay.send(&request, &[]).unwrap_err();
        assert_eq!(refused.kind, "unconnected");
        let detail = refused.detail.get("unconnected");
        assert_eq!(detail.and_then(Value::as_str), told);
    }
    replay.finish().unwrap();
}

#[test]
fn a_file_that_is_no_cassette_says_why_and_what_it_meant() {
    let refused = Cassette::read("[", "{}").unwrap_err();
    assert_eq!(refused.kind, "not_json");
    let misspelt = json!({
        "version": 1,
        "exchanges": [{
            "request": { "method": "GET", "url": "https://api.example/", "headers": [],
                         "body": { "text": [] } },
            "failure": "timed_ot",
        }],
    });
    let refused = Cassette::read(&misspelt.to_string(), "{}").unwrap_err();
    assert_eq!(
        (refused.kind, &refused.detail["meant"]),
        ("invalid", &json!("timed_out"))
    );
    let long = Cassette::read(&one().written().unwrap(), r#"{ "bytes": 10 }"#).unwrap_err();
    assert_eq!(long.kind, "too_long");
    let limits = Cassette::read("{}", r#"{ "lines": 1 }"#).unwrap_err();
    assert_eq!(limits.kind, "request");
}

#[test]
fn a_scrub_takes_out_what_it_is_told_of_and_refuses_what_it_cannot() {
    let token = Secret::new(b"n0tAr3alKn0wnS3cr3t", None);
    let file = json!({
        "version": 1,
        "exchanges": [{
            "request": { "method": "GET",
                         "url": "https://files.example/v1/n0tAr3alKn0wnS3cr3t/r.pdf",
                         "headers": [], "body": { "text": [] } },
            "response": { "status": 200, "headers": [], "body": { "text": ["acct-829"] } },
        }],
    });
    let cassette = Cassette::read(&file.to_string(), "{}").unwrap();
    let account = Secret::new(b"acct-829", None);
    let scrub = json!({ "knowing": [0], "replacing": [[1, "acct-1"]] });
    let scrubbed = cassette
        .scrubbed(&scrub.to_string(), &[&token, &account])
        .unwrap();
    let text = scrubbed.exchanges();
    assert!(!text.contains("n0tAr3al"), "{text}");
    assert!(text.contains("acct-1"), "{text}");
    assert!(!text.contains("acct-829"), "{text}");
    let unhanded = cassette.scrubbed(r#"{ "knowing": [2] }"#, &[]).unwrap_err();
    assert_eq!(
        unhanded.message,
        "the request names the secret at 2, which the call was not handed"
    );
    for rules in [
        json!({ "known": [0] }),
        json!({ "handed": [0] }),
        json!({ "marker_key": 0 }),
    ] {
        let given = json!({ "rules": rules });
        let refused = cassette
            .scrubbed(&given.to_string(), &[&token])
            .unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            (
                "request",
                "a scrub's rules know and hand no values: each secret is a handle `knowing` names"
            )
        );
    }
    let shape = json!({ "rules": { "shapes": [{ "name": "bad", "pattern": "(" }] } });
    assert_eq!(
        cassette.scrubbed(&shape.to_string(), &[]).unwrap_err().kind,
        "pattern"
    );
    let all = json!({
        "rules": { "shapes": [{ "standard": 0 }] },
        "renumbering": { "digits": [3, 3], "first": 100 },
        "keeping": ["x-request-id"],
        "showing": ["x-hub-signature"],
        "at_most": 4,
    });
    let scrubbed = cassette.scrubbed(&all.to_string(), &[]).unwrap();
    let body = &parsed(&scrubbed.exchanges())["exchanges"][0]["response"]["body"];
    assert_eq!(body, &json!({ "omitted": "too_long" }));
    assert_eq!(cassette.scrubbed("[]", &[]).unwrap_err().kind, "request");
}

#[test]
fn a_leak_is_refused_by_the_places_it_is_at_and_never_by_the_secret() {
    let token = Secret::new(TOKEN, None);
    // The token in hex, a spelling the redactor does not take out and the
    // gate still finds.
    let file = json!({
        "version": 1,
        "exchanges": [{
            "request": { "method": "GET", "url": "https://api.example/", "headers": [],
                         "body": { "text": [] } },
            "response": { "status": 200, "headers": [],
                          "body": { "text": ["746f6b2d396638653764366335623461"] } },
        }],
    });
    let cassette = Cassette::read(&file.to_string(), "{}").unwrap();
    let refused = cassette
        .scrubbed(r#"{ "knowing": [0] }"#, &[&token])
        .unwrap_err();
    assert_eq!(refused.kind, "leak");
    let places = refused.detail["places"].as_array().unwrap();
    assert_ne!(places, &Vec::<serde_json::Value>::new());
    let shown = refused.json();
    let hexed = "746f6b2d396638653764366335623461";
    assert!(!shown.contains("tok-9f8e"), "{shown}");
    assert!(!shown.contains(hexed), "{shown}");
}

#[test]
fn a_replay_answers_what_matches_and_says_what_strayed() {
    let replay = Replay::new(&one(), r#"{ "matching": { "paths": ["/v1/notes/{id}"] } }"#).unwrap();
    let answer = parsed(
        &replay
            .send(&sent("https://api.example/v1/notes/8"), &[])
            .unwrap(),
    );
    assert_eq!(answer["status"], 200);
    assert_eq!(answer["body"], json!({ "text": "{\"id\":7}" }));
    // Each header as the cassette holds it, one the scrub kept included.
    assert_eq!(
        answer["headers"],
        json!([
            ["content-type", "application/json"],
            ["x-request-id", "r-7"]
        ])
    );
    let stray = replay
        .send(&sent("https://api.example/v1/other"), &[])
        .unwrap_err();
    assert_eq!(stray.kind, "refused");
    let strayed = replay.finish().unwrap_err();
    assert_eq!(strayed.kind, "strayed");
    assert_eq!(
        strayed.detail["unmatched"],
        json!(["GET https://api.example/v1/other"])
    );
    assert_eq!(strayed.detail["unused"], json!([]));
    let unused = Replay::new(&one(), "{}").unwrap().finish().unwrap_err();
    assert_eq!(
        unused.detail["unused"],
        json!([{ "place": 0, "request": "GET https://api.example/v1/notes/7" }])
    );
    assert!(format!("{replay:?}").starts_with("Replay"));
}

#[test]
fn a_replay_takes_its_rules_and_refuses_what_it_cannot_read() {
    let rules = json!({
        "matching": { "query": ["page"], "headers": ["accept"] },
        "repeating": true,
        "in_order": true,
        "strays_answered": true,
    });
    let replay = Replay::new(&one(), &rules.to_string()).unwrap();
    let accepted = json!({
        "method": "GET",
        "url": "https://api.example/v1/notes/7?ignored=1",
        "headers": [["accept", "application/json"]],
    });
    for _ in 0..2 {
        assert!(replay.send(&accepted.to_string(), &[]).is_ok());
    }
    assert!(
        replay
            .send(&sent("https://api.example/v1/notes/7"), &[])
            .is_err()
    );
    assert_eq!(replay.finish(), Ok(()));
    let template = Replay::new(&one(), r#"{ "matching": { "paths": ["relative"] } }"#);
    let template = template.unwrap_err();
    assert_eq!(
        (template.kind, &template.detail["place"]),
        ("relative", &json!(0))
    );
    assert_eq!(Replay::new(&one(), "[]").unwrap_err().kind, "request");
}

#[test]
fn a_request_takes_each_secret_by_its_place_and_a_method_http_sends() {
    let token = Secret::new(TOKEN, Some("API_TOKEN"));
    let written = json!({
        "method": "POST",
        "url": [{ "plain": "https://api.example/v1/notes?key=" }, { "secret": 0 }],
        "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
        "body": { "text": "{}" },
        "sealed": true,
    });
    let made = request(&written.to_string(), &[&token]).unwrap();
    assert_eq!(made.method, Method::Post);
    assert!(made.sealed);
    assert_eq!(made.body, b"{}");
    assert!(made.url.holds_secret());
    let shown = format!("{made:?}");
    assert!(!shown.contains("tok-9f8e"), "{shown}");
    for method in ["GET", "HEAD", "PUT", "PATCH", "DELETE"] {
        let given = json!({ "method": method, "url": "https://api.example/" });
        assert!(request(&given.to_string(), &[]).is_ok(), "{method}");
    }
    let lower = json!({ "method": "get", "url": "https://api.example/" });
    let refused = request(&lower.to_string(), &[]).unwrap_err();
    assert_eq!(
        refused.message,
        "the method is none of GET, HEAD, POST, PUT, PATCH and DELETE"
    );
    let unhanded = json!({ "method": "GET", "url": [{ "secret": 0 }] });
    let refused = request(&unhanded.to_string(), &[]).unwrap_err();
    assert_eq!(refused.kind, "request");
    let put = |body: Value| {
        json!({ "method": "PUT", "url": "https://api.example/", "body": body }).to_string()
    };
    let bytes = request(&put(json!({ "base64": "/wA=" })), &[]).unwrap();
    assert_eq!(bytes.body, [0xff, 0]);
    let refused = request(&put(json!({ "base64": "%" })), &[]).unwrap_err();
    assert_eq!(refused.message, "the body is no base64");
}

/// A recorder that records by a clock standing at the start of 2027.
fn recorder(recording: &Value, secrets: &[&Secret]) -> Recorder {
    Recorder::new(&recording.to_string(), secrets, || {
        Instant::of(1_798_761_600_000).ok()
    })
    .unwrap()
}

#[test]
fn a_recorder_asks_the_host_to_send_and_hands_over_no_secret_it_sent() {
    let token = Secret::new(TOKEN, Some("API_TOKEN"));
    let recorder = recorder(&json!({ "naming": true, "timing": true }), &[]);
    let signed = json!({
        "method": "GET",
        "url": "https://api.example/v1/notes/7",
        "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
    });
    let task = asked(recorder.send(&signed.to_string(), &[&token]));
    assert_eq!(task.question(), r#"{"call":"send","port":"http"}"#);
    let echoed = json!({ "ok": {
        "status": 200,
        "headers": [["content-type", "text/plain"], ["x-request-id", "r-829"]],
        "body": { "text": "your token is tok-9f8e7d6c5b4a" },
    } });
    let answer = parsed(&done(task.answer(&echoed.to_string())).unwrap());
    assert_eq!(
        answer["body"],
        json!({ "text": "your token is tok-9f8e7d6c5b4a" })
    );
    // The code under test reads every header as the host's client gave it.
    assert_eq!(
        answer["headers"],
        json!([["content-type", "text/plain"], ["x-request-id", "r-829"]])
    );
    let binary = json!({ "ok": { "status": 204, "body": { "base64": "/wA=" } } });
    let task = asked(recorder.send(&sent("https://api.example/v1/bytes"), &[]));
    let answer = parsed(&done(task.answer(&binary.to_string())).unwrap());
    assert_eq!(answer["body"], json!({ "base64": "/wA=" }));
    let unkept = json!({ "ok": { "status": 200, "body": null } });
    let task = asked(recorder.send(&sent("https://api.example/v1/long"), &[]));
    let answer = parsed(&done(task.answer(&unkept.to_string())).unwrap());
    assert_eq!(answer["body"], Value::Null);
    let cassette = recorder.cassette().unwrap();
    let file = cassette.written().unwrap();
    assert!(!file.contains("tok-9f8e"), "{file}");
    assert!(file.contains("[REDACTED:API_TOKEN]"), "{file}");
    let held = parsed(&cassette.exchanges());
    assert_eq!(held["recorded_at"], "2027-01-01T00:00:00Z");
    assert_eq!(held["exchanges"][0]["latency_ms"], 0);
    assert_eq!(held["exchanges"].as_array().map(Vec::len), Some(3));
    assert!(format!("{recorder:?}").starts_with("Recorder"));
}

#[test]
fn a_clock_that_tells_no_time_leaves_the_recording_undated() {
    let recorder = Recorder::new("{}", &[], || None).unwrap();
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    done(task.answer(r#"{ "ok": { "status": 204, "body": null } }"#)).unwrap();
    let held = parsed(&recorder.cassette().unwrap().exchanges());
    assert_eq!(held["recorded_at"], Value::Null);
    assert_eq!(held["exchanges"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_recorder_records_how_a_request_went_unanswered() {
    let recorder = recorder(&json!({}), &[]);
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    let refused = done(task.answer(r#"{ "error": "timed_out" }"#)).unwrap_err();
    assert_eq!(refused.kind, "timed_out");
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    let unknown = done(task.answer(r#"{ "error": "gone" }"#)).unwrap_err();
    assert_eq!(
        (unknown.kind, unknown.message.as_str()),
        (
            "request",
            "the answer cannot be read: the way a request went unanswered"
        )
    );
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    let unread = done(task.answer(r#"{ "ok": { "status": 200, "body": { "base64": "%" } } }"#));
    assert_eq!(unread.unwrap_err().kind, "request");
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    let unread = done(task.answer(r#"{ "ok": { "status": "200" } }"#));
    assert_eq!(unread.unwrap_err().kind, "request");
    let held = parsed(&recorder.cassette().unwrap().exchanges());
    assert_eq!(held["exchanges"][0]["failure"], "timed_out");
}

#[test]
fn a_recording_longer_than_a_file_is_read_is_refused_as_its_format() {
    // Each body is as long as one is kept, and the file of them all is
    // longer than a reader takes.
    let recorder = recorder(&json!({}), &[]);
    let long = json!({ "ok": { "status": 200, "body": { "text": "a".repeat(1 << 20) } } });
    for _ in 0..17 {
        let task = asked(recorder.send(&sent("https://api.example/"), &[]));
        assert!(done(task.answer(&long.to_string())).is_ok());
    }
    assert_eq!(recorder.cassette().unwrap_err().kind, "format");
}

/// The host sends what a recorder hands it, so a secret bound to other hosts
/// is refused before it is asked.
#[test]
fn a_request_that_takes_a_bound_secret_elsewhere_is_refused_before_the_host_is_asked() {
    let recorder = recorder(&json!({}), &[]);
    let signed = json!({
        "method": "GET",
        "url": "https://api.example/",
        "headers": [["authorization", [{ "secret": 0 }]]],
    })
    .to_string();
    let token = |host: &str| {
        let token = Secret::new(TOKEN, Some("API_TOKEN"));
        token.bound_to(&[host], false).unwrap()
    };
    let refused = done(recorder.send(&signed, &[&token("cdn.example")])).unwrap_err();
    assert_eq!(refused.kind, "refused");
    assert!(
        refused.message.contains("in the secret API_TOKEN"),
        "{refused}"
    );
    assert!(recorder.host.taken().is_none());
    drop(asked(recorder.send(&signed, &[&token("api.example")])));
}

#[test]
fn a_request_no_client_sends_is_refused_before_the_host_is_asked() {
    let recorder = recorder(&json!({}), &[]);
    let broken = json!({
        "method": "GET",
        "url": "https://api.example/",
        "headers": [["bad name", "x"]],
    });
    let refused = done(recorder.send(&broken.to_string(), &[])).unwrap_err();
    assert_eq!(refused.kind, "unsendable");
    assert!(recorder.host.taken().is_none());
    let task = asked(recorder.send(&sent("https://api.example/"), &[]));
    let answer = done(task.answer(r#"{ "ok": { "status": 200, "body": { "text": "" } } }"#));
    assert!(answer.is_ok());
    assert_eq!(done(recorder.send("{}", &[])).unwrap_err().kind, "request");
    let client = Sender(Arc::new(Host::default()));
    let request = Request::new(Method::Get, "https://api.example/".into());
    let alone = lunarlight_port::poll_once(client.send(request));
    assert!(matches!(
        alone,
        Poll::Ready(Err(error)) if error.unanswered() == UnansweredKind::Unconnected
    ));
}

#[test]
fn a_recorder_refuses_rules_it_cannot_read() {
    let wrong = Recorder::new(r#"{ "scrubs": {} }"#, &[], || None).unwrap_err();
    assert_eq!(wrong.kind, "request");
    let unhanded = Recorder::new(r#"{ "scrub": { "knowing": [0] } }"#, &[], || None);
    assert_eq!(unhanded.unwrap_err().kind, "request");
}
