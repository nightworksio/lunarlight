//! `vectors/cassette/`, through the surface's `cassette` module: each
//! cassette read, replayed or scrubbed as the vector asks.

#![cfg(feature = "cassette")]

use crate::surface::cassette::{Cassette, Replay};
use crate::surface::redact::standard;
use crate::surface::secret::Secret;
use lunarlight_testkit::vectors::{Vector, answer_vectors, files};
use serde_json::{Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cassette");

/// The text of the cassette `input` holds or names, and whether it is a
/// file.
fn cassette(input: &Value) -> (String, bool) {
    match input["file"].as_str() {
        Some(file) => {
            let name = file.strip_prefix("../").unwrap();
            let every = files(VECTORS).unwrap();
            let found = every.into_iter().find(|(path, _)| path == name);
            let (_, bytes) = found.unwrap_or_else(|| panic!("{name} is no file"));
            (String::from_utf8(bytes).unwrap(), true)
        }
        None => (input["cassette"].to_string(), false),
    }
}

/// The rules of the replay `input` asks for, as the bridge reads them.
fn rules(input: &Value) -> String {
    let matching = match &input["matching"] {
        Value::Null => json!({}),
        given => given.clone(),
    };
    json!({
        "matching": matching,
        "repeating": input["repeating"] == true,
        "in_order": input["in_order"] == true,
    })
    .to_string()
}

/// How many requests the replay held no answer to so far.
fn unmatched(replay: &Replay) -> usize {
    replay.finish().map_or_else(
        |strayed| strayed.detail["unmatched"].as_array().map_or(0, Vec::len),
        |()| 0,
    )
}

/// What a replay of `cassette` answers the requests of `input`, as the
/// vectors write it, or the error of a path template it cannot read.
fn replayed(input: &Value, cassette: &Cassette) -> Value {
    let replay = match Replay::new(cassette, &rules(input)) {
        Ok(replay) => replay,
        Err(refused) => return json!({ "error": refused.kind }),
    };
    let mut answers = Vec::new();
    let mut before = 0;
    for asked in input["requests"].as_array().unwrap() {
        let request = json!({
            "method": asked["method"],
            "url": asked["url"],
            "headers": asked["headers"],
            "body": { "text": asked["body"] },
        });
        let answer = replay.send(&request.to_string(), &[]);
        let now = unmatched(&replay);
        answers.push(match answer {
            Ok(text) => {
                let response: Value = serde_json::from_str(&text).unwrap();
                json!({
                    "status": response["status"],
                    "headers": response["headers"],
                    "body": response["body"]["text"],
                })
            }
            Err(_) if now > before => Value::Null,
            Err(failure) => json!({ "failure": failure.kind }),
        });
        before = now;
    }
    let unused: Vec<Value> = replay.finish().map_or_else(
        |strayed| {
            let unused = strayed.detail["unused"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            unused.into_iter().map(|one| one["place"].clone()).collect()
        },
        |()| Vec::new(),
    );
    json!({ "ok": { "answers": answers, "unmatched": before, "unused": unused } })
}

/// What a scrub of the rules `given` makes of `cassette`: the shapes it
/// names beside those that ship, the secrets it knows and the names it
/// replaces, each a handle, and what it renumbers and keeps.
fn scrubbed(given: &Value, cassette: &Cassette) -> Value {
    let shipped: Vec<String> = serde_json::from_str(&standard().unwrap()).unwrap();
    let mut shapes: Vec<Value> = (0..shipped.len())
        .map(|place| json!({ "standard": place }))
        .collect();
    shapes.extend(given["shapes"].as_array().into_iter().flatten().cloned());
    let listed = |name: &str| given[name].as_array().cloned().unwrap_or_default();
    let (knowing, replacing) = (listed("knowing"), listed("replacing"));
    let held: Vec<Secret> = knowing
        .iter()
        .chain(replacing.iter().map(|pair| &pair[0]))
        .map(|secret| Secret::new(secret.as_str().unwrap().as_bytes(), None))
        .collect();
    let lent: Vec<&Secret> = held.iter().collect();
    let replaced = (knowing.len()..).zip(&replacing);
    let mut scrub = json!({
        "rules": { "shapes": shapes },
        "knowing": (0..knowing.len()).collect::<Vec<_>>(),
        "replacing": replaced.map(|(place, pair)| json!([place, pair[1]])).collect::<Vec<_>>(),
        "keeping": listed("keeping"),
        "showing": listed("showing"),
    });
    let ids = &given["renumbering"];
    if ids.is_object() {
        scrub["renumbering"] =
            json!({ "digits": [ids["fewest"], ids["most"]], "first": ids["first"] });
    }
    if given["at_most"].is_u64() {
        scrub["at_most"] = given["at_most"].clone();
    }
    match cassette.scrubbed(&scrub.to_string(), &lent) {
        Ok(scrubbed) => {
            json!({ "ok": serde_json::from_str::<Value>(&scrubbed.exchanges()).unwrap() })
        }
        Err(refused) => json!({ "error": refused.kind }),
    }
}

/// The answer the bridge gives `input`, in the shape of its `expect`.
fn answer(case: &str, input: &Value) -> Value {
    let (text, is_file) = cassette(input);
    let limits = match input["limits"]["bytes"].as_u64() {
        Some(bytes) => json!({ "bytes": bytes }),
        None => json!({}),
    };
    let cassette = match Cassette::read(&text, &limits.to_string()) {
        Ok(cassette) => cassette,
        Err(refused) => {
            return match refused.detail.get("meant") {
                Some(meant) => json!({ "error": refused.kind, "meant": meant }),
                None => json!({ "error": refused.kind }),
            };
        }
    };
    if is_file && input.get("limits").is_none() {
        assert_eq!(cassette.written().unwrap(), text, "{case}");
    }
    if input["requests"].is_array() {
        replayed(input, &cassette)
    } else if input["scrub"].is_object() {
        scrubbed(&input["scrub"], &cassette)
    } else {
        json!({ "ok": serde_json::from_str::<Value>(&cassette.exchanges()).unwrap() })
    }
}

#[test]
fn every_cassette_vector_is_answered_through_the_bridge() {
    let ran = answer_vectors(VECTORS, "cassette", |vector: Vector| {
        let answer = answer(&vector.case, &vector.input);
        (vector.expect, answer)
    })
    .unwrap();
    assert!(ran > 50, "vectors/cassette is read");
}
