//! `egress`: a dial and a handshake judged through the C ABI as the
//! bridge judges them, the host's resolver asked through a task, and a
//! policy, a task or an answer that is not there refused.

use std::ptr;

use lunarlight_bridge::Step as Bridged;
use lunarlight_bridge::egress::Egress as Judged;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_c::egress::{
    lunarlight_egress_dialing, lunarlight_egress_free, lunarlight_egress_new,
    lunarlight_egress_opening, lunarlight_lookup_task_answer, lunarlight_lookup_task_free,
    lunarlight_lookup_task_question,
};
use lunarlight_c::secret::LunarlightSecrets;
use serde_json::json;

use super::surface::egress::{Egress, Lookup};
use super::surface::secret::{Secret, lent};
use super::surface::{Failure, Out, Step, called};
use super::{NOT_UTF8, NOWHERE, UNREAD, declined, nowhere, said};

/// A policy that lets a connection out to the internet and nowhere else.
const POLICY: &str = r#"{ "outward": "only", "hosts": null, "special_use": "refused" }"#;

/// What the resolver answers for every name.
const RESOLVED: &str = r#"{ "ok": ["192.88.99.10"] }"#;

/// A token, which a handshake's header carries as a handle.
const TOKEN: &[u8] = b"tok-4f9a";

/// What the step through the C ABI comes to, with each question it asks
/// and the answer it is given.
fn through(mut step: Step<Lookup>) -> (Vec<String>, Result<String, Failure>) {
    let mut asked = Vec::new();
    loop {
        match step {
            Step::Done(done) => return (asked, done.map(String::from)),
            Step::Asks(task) => {
                asked.push(task.question().to_owned());
                step = task.answer(RESOLVED);
            }
        }
    }
}

/// What the bridge's own step comes to, in the same shape.
fn bridged(mut step: Bridged<String>) -> (Vec<String>, Result<String, Failure>) {
    let mut asked = Vec::new();
    loop {
        match step {
            Bridged::Done(done) => return (asked, done),
            Bridged::Asks(task) => {
                asked.push(task.question().to_owned());
                step = task.answer(RESOLVED);
            }
        }
    }
}

#[test]
fn a_dial_and_a_handshake_are_judged_as_the_bridge_judges_them() {
    let egress = Egress::new(POLICY).unwrap();
    let judged = Judged::new(POLICY).unwrap();
    for host in ["api.out-there", "a_b.out-there", "127.0.0.1"] {
        let dial = json!({ "host": host, "port": 443, "tls": true, "held": null }).to_string();
        let dialed = through(egress.dialing(&dial));
        assert_eq!(dialed, bridged(judged.dialing(&dial)), "{host}");
    }
    let token = Secret::new(TOKEN, None);
    let held = Held::new(TOKEN, None);
    let handshake = json!({
        "url": "wss://api.out-there/",
        "headers": [["authorization", [{ "plain": "Bearer " }, { "secret": 0 }]]],
        "cleartext": false,
        "held": null,
    })
    .to_string();
    let opened = through(egress.opening(&handshake, &[&token]));
    assert_eq!(opened, bridged(judged.opening(&handshake, &[&held])));
    assert_eq!(opened.0.len(), 1);
    let unhanded = through(egress.opening(&handshake, &[]));
    assert_eq!(unhanded.1.map_err(|failure| failure.kind), Err("request"));
    assert_eq!(Egress::new("{}").err(), Judged::new("{}").err());
}

#[test]
fn a_task_given_up_on_is_freed_and_one_answered_wrong_is_refused() {
    let egress = Egress::new(POLICY).unwrap();
    let dial = json!({ "host": "api.out-there", "port": 443, "tls": true, "held": null });
    let Step::Asks(task) = egress.dialing(&dial.to_string()) else {
        panic!("a name is looked up by the host's resolver");
    };
    drop(task);
    let Step::Asks(task) = egress.dialing(&dial.to_string()) else {
        panic!("a name is looked up by the host's resolver");
    };
    let Step::Done(refused) = task.answer("[]") else {
        panic!("an answer that cannot be read ends the dial");
    };
    assert_eq!(refused.err().map(|failure| failure.kind), Some("request"));
}

#[test]
fn a_policy_a_task_or_an_answer_that_is_not_there_is_refused() {
    let dial = r#"{ "host": "api.out-there", "port": 443, "tls": true }"#;
    let none = LunarlightSecrets {
        ptr: ptr::null(),
        len: 0,
    };
    let (mut task, mut next) = (Out::uninit(), Out::uninit());
    let refused = [
        called(|out, failure| {
            // SAFETY: the dial is lent for the call.
            unsafe {
                lunarlight_egress_dialing(
                    None,
                    dial.as_ptr(),
                    dial.len(),
                    out,
                    Some(&mut task),
                    failure,
                )
            }
        }),
        called(|out, failure| {
            // SAFETY: the handshake is lent for the call, and no secret.
            unsafe {
                lunarlight_egress_opening(
                    None,
                    b"{}".as_ptr(),
                    2,
                    none,
                    out,
                    Some(&mut next),
                    failure,
                )
            }
        }),
    ];
    for refused in refused {
        assert_eq!(said(&declined(refused)), ("request", "the policy is null"));
    }
    let question = called(|out, failure| lunarlight_lookup_task_question(None, out, failure));
    assert_eq!(said(&declined(question)), ("request", "the task is null"));
    let mut after = Out::uninit();
    let answer = called(|out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_lookup_task_answer(
                None,
                RESOLVED.as_ptr(),
                RESOLVED.len(),
                out,
                Some(&mut after),
                failure,
            )
        }
    });
    assert_eq!(said(&declined(answer)), ("request", "the task is null"));
    lunarlight_lookup_task_free(None);
    lunarlight_egress_free(None);
    let egress = Egress::new(POLICY).unwrap();
    let mut asks = Out::uninit();
    let unwritten = nowhere(|failure| {
        // SAFETY: the dial is lent for the call.
        unsafe {
            lunarlight_egress_dialing(
                egress.0.lent(),
                dial.as_ptr(),
                dial.len(),
                None,
                Some(&mut asks),
                failure,
            )
        }
    });
    assert_eq!(said(&unwritten), ("request", NOWHERE));
}

#[test]
fn a_text_that_is_not_utf8_is_refused() {
    let made = called(|out, failure| {
        // SAFETY: the bytes are lent for the call.
        unsafe { lunarlight_egress_new(NOT_UTF8.as_ptr(), 2, out, failure) }
    });
    assert_eq!(said(&declined(made)), UNREAD);
    let egress = Egress::new(POLICY).unwrap();
    let token = Secret::new(TOKEN, None);
    let handles = [token.0.lent().map_or(ptr::null(), ptr::from_ref)];
    let (mut dialed, mut opened) = (Out::uninit(), Out::uninit());
    let refused = [
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe {
                lunarlight_egress_dialing(
                    egress.0.lent(),
                    NOT_UTF8.as_ptr(),
                    2,
                    out,
                    Some(&mut dialed),
                    failure,
                )
            }
        }),
        called(|out, failure| {
            // SAFETY: the bytes and the handle are lent for the call.
            unsafe {
                lunarlight_egress_opening(
                    egress.0.lent(),
                    NOT_UTF8.as_ptr(),
                    2,
                    lent(&handles),
                    out,
                    Some(&mut opened),
                    failure,
                )
            }
        }),
    ];
    for refused in refused {
        assert_eq!(said(&declined(refused)), UNREAD);
    }
}
