//! `vectors/egress/`, through the surface's `egress` module: the dials and
//! the WebSocket handshakes a policy judges, with every name it looks up
//! answered from the vector's `names`, and the ranges refused as internal.
//! A proxy's URL and a list of pins are for a host that speaks to a proxy
//! or makes its TLS itself, which the bridge carries neither of: their
//! directories are marked `PASSED-OVER-BY-BRIDGE.md`, and those of a
//! tunnel and a request through the policy `CRATE-ONLY.md`.

#![cfg(feature = "egress")]

use crate::surface::Step;
use crate::surface::egress::{Egress, internal_ranges};
use crate::surface::secret::Secret;
use lunarlight_testkit::vectors::{Vector, answer_vectors_with, carried};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/egress");

/// The answer of the resolver the vector's `names` describe to
/// `question`: the addresses a name stands for, nothing for a name it does
/// not hold, and a failure for one it fails. A name carries no case, so it
/// is looked up whatever case the host is asked in.
fn resolved(question: &str, names: &Value) -> String {
    let question: Value = serde_json::from_str(question).unwrap();
    assert_eq!(question["port"], "resolver");
    assert_eq!(question["call"], "addresses");
    let host = question["host"].as_str().unwrap();
    let found = names
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.eq_ignore_ascii_case(host))
        .map(|(_, answer)| answer)
        .next();
    match found {
        None => json!({ "ok": [] }),
        Some(Value::String(_)) => json!({ "error": "unresolved" }),
        Some(addresses) => json!({ "ok": addresses }),
    }
    .to_string()
}

/// What the step `$step` comes to, with every question answered from
/// `$names`: the answer as the bridge writes it, or its failure.
macro_rules! looked_up {
    ($step:expr, $names:expr) => {{
        let mut step = $step;
        loop {
            match step {
                Step::Done(done) => break done.map(String::from),
                Step::Asks(task) => {
                    let answer = resolved(task.question(), $names);
                    step = task.answer(&answer);
                }
            }
        }
    }};
}

/// The secret a connection carries, under the name and bound to the hosts
/// `bound` says, or under none and to nothing where it is `null`.
fn token(bound: &Value) -> Secret {
    if bound.is_null() {
        return Secret::new(b"tok-4f9a", None);
    }
    let token = Secret::new(b"tok-4f9a", bound["name"].as_str());
    let hosts = bound["hosts"].to_string();
    token
        .bound_to_listed(&hosts, bound["plain"] == true)
        .unwrap()
}

/// The object `described` as a request of the bridge, without each member a
/// vector says is not there by writing null.
fn stated(mut described: Value) -> String {
    if let Some(members) = described.as_object_mut() {
        members.retain(|_, member| !member.is_null());
    }
    described.to_string()
}

/// The answer the bridge gives `input` of the kind `kind`, in the shape of
/// its `expect`.
fn answer(kind: &str, input: &Value) -> Value {
    if kind == "ranges" {
        return json!({ "ok": serde_json::from_str::<Value>(&internal_ranges()).unwrap() });
    }
    let egress = Egress::new(&stated(input["policy"].clone())).unwrap();
    let names = &input["names"];
    let held = input["held"].clone();
    let token = token(&input["bound"]);
    let judged = match kind {
        "dial" => {
            let dial = json!({
                "host": input["host"],
                "port": input["port"],
                "tls": input["tls"],
                "cleartext": input["cleartext"] == true,
                "held": held,
            });
            looked_up!(egress.dialing(&stated(dial), &[&token]), names)
        }
        "handshake" => {
            let signed = input["signed"] == true;
            let headers = if signed {
                json!([["authorization", [{ "secret": 0 }]]])
            } else {
                json!([])
            };
            let handshake = json!({
                "url": input["url"],
                "headers": headers,
                "cleartext": input["cleartext"],
                "held": held,
            });
            looked_up!(egress.opening(&stated(handshake), &[&token]), names)
        }
        _ => panic!("{kind} is no kind of case the bridge answers"),
    };
    match judged {
        Ok(text) => json!({ "ok": serde_json::from_str::<Value>(&text).unwrap() }),
        Err(failure) if failure.kind == "misdirected" => {
            assert_eq!(failure.detail["secret"], input["bound"]["name"]);
            json!({ "error": failure.kind, "reason": failure.detail["reason"] })
        }
        Err(failure) => json!({ "error": failure.kind }),
    }
}

#[test]
fn every_egress_vector_the_bridge_carries_is_answered_through_it() {
    let kept: Vec<String> = carried(VECTORS, "BRIDGE")
        .unwrap()
        .into_iter()
        .map(|(case, _)| case)
        .collect();
    let ran = answer_vectors_with(
        VECTORS,
        "egress",
        |case, text| kept.iter().any(|carried| carried == case).then_some(text),
        |vector: Vector| {
            let (kind, _) = vector.case.split_once('/').unwrap();
            let answer = answer(kind, &vector.input);
            (vector.expect, answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/egress holds no dial or handshake");
}
