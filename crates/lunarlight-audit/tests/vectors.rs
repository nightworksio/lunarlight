//! The shared vectors of `vectors/audit/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `record/…`: `input` is `{ "actor", "action", "target", "at", "drawn"
//!   }`: what `Audit::record` is handed, the instant the clock reads, in
//!   RFC 3339, and the random bytes the key's suffix is drawn from, in
//!   hexadecimal. The log's prefix is `audit`. `expect` is `{ "ok": {
//!   "key", "value" } }`, the parts of the key the entry is kept under
//!   below the prefix, its instant and its suffix, and the bytes it is kept
//!   as, as text. An error is the kind of the entry that is not written:
//!   `empty`, `too_long` or `control`, each with the `field` it is about,
//!   and `clock`, an instant before the Unix epoch.
//!
//! An entry's instant is twenty decimal digits of nanoseconds since the
//! Unix epoch, and its suffix the drawn bytes in lowercase hexadecimal.
//! Its bytes are the JSON object `{"actor","action","target","at"}`, in
//! that order, each a string quoted as `JSON.stringify` quotes it, `at`
//! the instant, with no space.

#[cfg(test)]
mod runner {
    use std::sync::Arc;

    use lunarlight_audit::Audit;
    use lunarlight_store::Kv;
    use lunarlight_testkit::vectors::{Vector, unhex};
    use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// An entry as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Recorded {
        actor: String,
        action: String,
        target: String,
        at: String,
        drawn: String,
    }

    fn recorded(input: Json) -> Json {
        let recorded: Recorded = serde_json::from_value(input).unwrap();
        let drawn = unhex(&recorded.drawn).unwrap();
        let kv = Arc::new(FakeKv::default());
        let clock = StoppedClock::at(recorded.at.parse().unwrap());
        let audit = Audit::new("audit", Arc::clone(&kv), clock, FakeRandom::of(drawn));
        let entry = audit.record(&recorded.actor, &recorded.action, &recorded.target);
        match answered(entry).unwrap() {
            Ok(_) => {
                let pairs = answered(kv.list(&[])).unwrap().unwrap();
                let [pair] = pairs.as_slice() else {
                    panic!("one entry is kept, and {} are", pairs.len());
                };
                json!({ "ok": {
                    "key": pair.key[1..],
                    "value": String::from_utf8(pair.value.clone()).unwrap(),
                } })
            }
            Err(error) => match error.field() {
                Some(field) => json!({ "error": error.kind(), "field": field.name() }),
                None => json!({ "error": error.kind() }),
            },
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/audit"),
            "audit",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("record") => recorded(vector.input),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
