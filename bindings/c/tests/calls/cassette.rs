//! `cassette`: a cassette read, scrubbed and replayed through the C ABI as
//! the bridge does it, a recorder that asks the host to send each request
//! and hands over no secret it sent, and a handle, a task or a text that
//! is not there refused.

use std::ptr;

use lunarlight_bridge::cassette as bridge;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_c::cassette::{
    lunarlight_cassette_exchanges, lunarlight_cassette_free, lunarlight_cassette_read,
    lunarlight_cassette_scrubbed, lunarlight_cassette_written, lunarlight_recorder_cassette,
    lunarlight_recorder_free, lunarlight_recorder_new, lunarlight_recorder_send,
    lunarlight_replay_finish, lunarlight_replay_free, lunarlight_replay_new,
    lunarlight_replay_send, lunarlight_send_task_answer, lunarlight_send_task_free,
    lunarlight_send_task_question,
};
use lunarlight_c::secret::LunarlightSecrets;
use serde_json::{Value, json};

use super::surface::cassette::{Cassette, Recorder, Replay, Sent};
use super::surface::redact::Told;
use super::surface::secret::Secret;
use super::surface::{Failure, Out, Step, Task, called, checked};
use super::{NOT_UTF8, NOWHERE, declined, nowhere, said};

/// A token, which a cassette never holds.
const TOKEN: &[u8] = b"tok-9f8e7d6c5b4a";

/// No secrets at all.
const NONE: LunarlightSecrets = LunarlightSecrets {
    ptr: ptr::null(),
    len: 0,
};

/// A cassette of one exchange: `GET https://api.example/v1/notes/7`,
/// answered with a note, as its file writes it.
fn one() -> String {
    json!({
        "version": 1,
        "recorded_at": "2026-12-14T09:00:00Z",
        "exchanges": [{
            "request": {
                "method": "GET",
                "url": "https://api.example/v1/notes/7",
                "headers": [["accept", "application/json"]],
                "body": { "text": [] },
            },
            "response": {
                "status": 200,
                "headers": [["content-type", "application/json"]],
                "body": { "text": ["{\"id\":7}"] },
            },
        }],
    })
    .to_string()
}

/// A request for `url`, which carries no secret.
fn sent(url: &str) -> String {
    json!({ "method": "GET", "url": url, "headers": [] }).to_string()
}

/// The message of the failure, of kind `request`, a call that must fail
/// wrote.
fn refusal<T>(result: Result<T, Failure>) -> String {
    let refused = declined(result);
    assert_eq!(refused.kind, "request");
    refused.message
}

/// The task the step asks with.
fn asked(step: Step<Sent>) -> Task<Sent> {
    match step {
        Step::Asks(task) => task,
        Step::Done(_) => panic!("a recorder asks the host to send"),
    }
}

/// What the step comes to once it is done.
fn done(step: Step<Sent>) -> Result<String, Failure> {
    match step {
        Step::Done(done) => done.map(|sent| sent.0),
        Step::Asks(_) => panic!("a recorder asks the host once"),
    }
}

#[test]
fn a_cassette_is_read_scrubbed_and_written_as_the_bridge_s() {
    let cassette = Cassette::read(&one(), "{}").unwrap();
    let held = bridge::Cassette::read(&one(), "{}").unwrap();
    assert_eq!(cassette.exchanges(), held.exchanges());
    assert_eq!(cassette.written(), held.written());
    let filed = json!({
        "version": 1,
        "exchanges": [{
            "request": { "method": "GET",
                         "url": "https://files.example/v1/n0tAr3alKn0wnS3cr3t/r.pdf",
                         "headers": [], "body": { "text": [] } },
            "response": { "status": 200, "headers": [], "body": { "text": ["acct-829"] } },
        }],
    })
    .to_string();
    let (token, account) = (b"n0tAr3alKn0wnS3cr3t", b"acct-829");
    let scrub = json!({ "knowing": [0], "replacing": [[1, "acct-1"]] }).to_string();
    let secrets = [Secret::new(token, None), Secret::new(account, None)];
    let kept = [Held::new(token, None), Held::new(account, None)];
    let scrubbed = Cassette::read(&filed, "{}").unwrap();
    let scrubbed = scrubbed.scrubbed(&scrub, &[&secrets[0], &secrets[1]]).unwrap();
    let bridged = bridge::Cassette::read(&filed, "{}").unwrap();
    let bridged = bridged.scrubbed(&scrub, &[&kept[0], &kept[1]]).unwrap();
    assert_eq!(scrubbed.exchanges(), bridged.exchanges());
    assert!(!scrubbed.exchanges().contains("n0tAr3al"));
    let misspelt = one().replace("\"exchanges\"", "\"exchange\"");
    assert_eq!(
        Cassette::read(&misspelt, "{}").err(),
        bridge::Cassette::read(&misspelt, "{}").err()
    );
    let unhanded = cassette.scrubbed(&scrub, &[]).err();
    assert_eq!(unhanded, held.scrubbed(&scrub, &[]).err());
}

#[test]
fn a_replay_answers_and_says_what_strayed_as_the_bridge_s() {
    let rules = r#"{ "matching": { "paths": ["/v1/notes/{id}"] } }"#;
    let cassette = Cassette::read(&one(), "{}").unwrap();
    let replay = Replay::new(&cassette, rules).unwrap();
    let held = bridge::Cassette::read(&one(), "{}").unwrap();
    let bridged = bridge::Replay::new(&held, rules).unwrap();
    for url in ["https://api.example/v1/notes/8", "https://api.example/v1/other"] {
        let through = replay.send(&sent(url), &[]);
        assert_eq!(through, bridged.send(&sent(url), &[]), "{url}");
    }
    assert_eq!(replay.finish(), bridged.finish());
    let relative = r#"{ "matching": { "paths": ["notes"] } }"#;
    assert_eq!(
        Replay::new(&cassette, relative).err(),
        bridge::Replay::new(&held, relative).err()
    );
    let unasked = Replay::new(&cassette, "{}").unwrap().finish();
    assert_eq!(unasked.map_err(|failure| failure.kind), Err("strayed"));
}

#[test]
fn a_recorder_asks_the_host_to_send_and_hands_over_no_secret_it_sent() {
    let told = Told::new();
    told.set(1_798_761_600_000.0);
    let recorder = Recorder::new(r#"{ "naming": true }"#, &[], &told).unwrap();
    let token = Secret::new(TOKEN, Some("API_TOKEN"));
    let signed = json!({
        "method": "GET",
        "url": "https://api.example/v1/notes/7",
        "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
    });
    let task = asked(recorder.send(&signed.to_string(), &[&token]));
    assert_eq!(task.question(), r#"{"call":"send","port":"http"}"#);
    let echoed = json!({ "ok": {
        "status": 200,
        "headers": [["content-type", "text/plain"]],
        "body": { "text": "your token is tok-9f8e7d6c5b4a" },
    } });
    let answer: Value = serde_json::from_str(&done(task.answer(&echoed.to_string())).unwrap())
        .unwrap();
    assert_eq!(answer["status"], 200);
    let dropped = sent("https://api.example/v1/dropped");
    drop(asked(recorder.send(&dropped, &[])));
    let task = asked(recorder.send(&sent("https://api.example/v1/down"), &[]));
    let down = done(task.answer(r#"{ "error": "unconnected" }"#));
    assert_eq!(down.map_err(|failure| failure.kind), Err("unconnected"));
    let cassette = recorder.cassette().unwrap();
    let file = cassette.written().unwrap();
    assert!(!file.contains("tok-9f8e"), "{file}");
    assert!(file.contains("[REDACTED:API_TOKEN]"), "{file}");
    assert!(!file.contains("dropped"), "{file}");
    let held: Value = serde_json::from_str(&cassette.exchanges()).unwrap();
    assert_eq!(held["recorded_at"], "2027-01-01T00:00:00Z");
    assert_eq!(held["exchanges"].as_array().map(Vec::len), Some(2));
    assert_eq!(held["exchanges"][1]["failure"], "unconnected");
}

#[test]
fn a_handle_or_a_task_that_is_not_there_is_refused() {
    let request = sent("https://api.example/");
    let (mut cassette, mut replay) = (Out::uninit(), Out::uninit());
    let refused = [
        called(|out, failure| lunarlight_cassette_exchanges(None, out, failure)),
        called(|out, failure| lunarlight_cassette_written(None, out, failure)),
    ];
    for refused in refused {
        assert_eq!(refusal(refused), "the cassette is null");
    }
    let scrubbed = checked(|failure| {
        // SAFETY: the scrub is lent for the call, and no secret.
        unsafe {
            lunarlight_cassette_scrubbed(
                None,
                b"{}".as_ptr(),
                2,
                NONE,
                Some(&mut cassette),
                failure,
            )
        }
    });
    assert_eq!(refusal(scrubbed), "the cassette is null");
    let played = checked(|failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_replay_new(None, b"{}".as_ptr(), 2, Some(&mut replay), failure) }
    });
    assert_eq!(refusal(played), "the cassette is null");
    let answered = called(|out, failure| {
        // SAFETY: the request is lent for the call, and no secret.
        unsafe {
            lunarlight_replay_send(None, request.as_ptr(), request.len(), NONE, out, failure)
        }
    });
    assert_eq!(refusal(answered), "the replay is null");
    let finished = checked(|failure| lunarlight_replay_finish(None, failure));
    assert_eq!(refusal(finished), "the replay is null");
    let mut task = Out::uninit();
    let recorded = called(|out, failure| {
        // SAFETY: the request is lent for the call, and no secret.
        unsafe {
            lunarlight_recorder_send(
                None,
                request.as_ptr(),
                request.len(),
                NONE,
                out,
                Some(&mut task),
                failure,
            )
        }
    });
    assert_eq!(refusal(recorded), "the recorder is null");
    let handed = called(|out, failure| lunarlight_recorder_cassette(None, out, failure));
    assert_eq!(refusal(handed), "the recorder is null");
    let unclocked = called(|out, failure| {
        // SAFETY: the recording is lent for the call, and no secret.
        unsafe { lunarlight_recorder_new(b"{}".as_ptr(), 2, NONE, None, out, failure) }
    });
    assert_eq!(refusal(unclocked), "the clock is null");
    let question = called(|out, failure| lunarlight_send_task_question(None, out, failure));
    assert_eq!(refusal(question), "the task is null");
    let mut next = Out::uninit();
    let answer = called(|out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_send_task_answer(None, b"{}".as_ptr(), 2, out, Some(&mut next), failure)
        }
    });
    assert_eq!(refusal(answer), "the task is null");
    lunarlight_send_task_free(None);
    lunarlight_recorder_free(None);
    lunarlight_replay_free(None);
    lunarlight_cassette_free(None);
}

#[test]
fn a_text_that_is_not_utf8_or_an_answer_with_nowhere_to_go_is_refused() {
    let told = Told::new();
    let cassette = Cassette::read(&one(), "{}").unwrap();
    let replay = Replay::new(&cassette, "{}").unwrap();
    let recorder = Recorder::new("{}", &[], &told).unwrap();
    let held = cassette.0.lent();
    let (mut read, mut scrubbed, mut played) = (Out::uninit(), Out::uninit(), Out::uninit());
    let (mut made, mut task) = (Out::uninit(), Out::uninit());
    let refused = [
        checked(|failure| {
            // SAFETY: the bytes and the limits are lent for the call.
            unsafe {
                lunarlight_cassette_read(
                    NOT_UTF8.as_ptr(),
                    2,
                    b"{}".as_ptr(),
                    2,
                    Some(&mut read),
                    failure,
                )
            }
        }),
        checked(|failure| {
            // SAFETY: the bytes are lent for the call, and no secret.
            unsafe {
                lunarlight_cassette_scrubbed(
                    held,
                    NOT_UTF8.as_ptr(),
                    2,
                    NONE,
                    Some(&mut scrubbed),
                    failure,
                )
            }
        }),
        checked(|failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_replay_new(held, NOT_UTF8.as_ptr(), 2, Some(&mut played), failure) }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call, and no secret.
            unsafe {
                lunarlight_replay_send(replay.0.lent(), NOT_UTF8.as_ptr(), 2, NONE, out, failure)
            }
        })
        .map(drop),
        checked(|failure| {
            // SAFETY: the bytes are lent for the call, and no secret.
            unsafe {
                lunarlight_recorder_new(
                    NOT_UTF8.as_ptr(),
                    2,
                    NONE,
                    told.0.lent(),
                    Some(&mut made),
                    failure,
                )
            }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call, and no secret.
            unsafe {
                lunarlight_recorder_send(
                    recorder.0.lent(),
                    NOT_UTF8.as_ptr(),
                    2,
                    NONE,
                    out,
                    Some(&mut task),
                    failure,
                )
            }
        })
        .map(drop),
    ];
    for refused in refused {
        assert_eq!(refusal(refused), "the text is not UTF-8");
    }
    let unwritten = nowhere(|failure| lunarlight_cassette_exchanges(held, None, failure));
    assert_eq!(said(&unwritten), ("request", NOWHERE));
}
