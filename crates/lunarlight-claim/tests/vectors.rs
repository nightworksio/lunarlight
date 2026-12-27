//! The shared vectors of `vectors/claim/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case below `read/` holds what a claim's file holds, as `text`, or as
//! `hex` where it is no text. `expect` is `{ "ok": { "free", "beat",
//! "lifetime_ms", "presence", "holder" } }`, the presence `null` where
//! nobody can be asked, or `{ "error", "value" }`: the kind of the refusal
//! by name, and the value a `malformed` one names.
//!
//! A case below `silence/` holds `looks`, what a waiter sees in turn: each
//! `slept_ms` after the look before, with `standing`, the claims there are
//! by their numbers, each `{ "beat", "lifetime_ms", "holder" }`. Its answer
//! is `{ "ok": [[…], …] }`, the numbers of the claims that were silent for
//! as long as their holders may be, after each look.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::time::Duration;

    use lunarlight_claim::{Error, Fence, Record, Watch};
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Text(Text),
        Hex(Hex),
        Silence(Silence),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Hex {
        hex: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Silence {
        looks: Vec<Look>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Look {
        slept_ms: u64,
        standing: BTreeMap<String, Standing>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Standing {
        beat: u64,
        lifetime_ms: u64,
        holder: String,
    }

    impl Standing {
        fn record(&self) -> Record {
            let Self {
                beat,
                lifetime_ms,
                holder,
            } = self;
            let written = format!(
                "lunarlight-claim 1\nstate held\nbeat {beat}\nlifetime-ms {lifetime_ms}\npresence -\nholder {holder}\n"
            );
            Record::read(written.as_bytes()).unwrap()
        }
    }

    fn read(bytes: &[u8]) -> Json {
        match Record::read(bytes) {
            Ok(record) => {
                assert_eq!(record.to_string().as_bytes(), bytes, "written again");
                json!({ "ok": {
                    "free": record.is_free(),
                    "beat": record.beat(),
                    "lifetime_ms": u64::try_from(record.lifetime().as_millis()).unwrap(),
                    "presence": record.presence(),
                    "holder": record.holder(),
                } })
            }
            Err(Error::Malformed { value }) => json!({ "error": "malformed", "value": value }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn silent(silence: &Silence) -> Json {
        let mut watch = Watch::new();
        let looked = silence.looks.iter().map(|look| {
            let standing: BTreeMap<Fence, Record> = look
                .standing
                .iter()
                .map(|(fence, standing)| (Fence::read(fence).unwrap(), standing.record()))
                .collect();
            watch.look(&standing, Duration::from_millis(look.slept_ms));
            standing
                .keys()
                .filter(|fence| watch.is_silent(**fence))
                .map(|fence| fence.get())
                .collect::<Vec<u64>>()
        });
        json!({ "ok": looked.collect::<Vec<_>>() })
    }

    /// The answer to a vector of `case`, as a vector holds it; one of no
    /// kind this runner knows is refused.
    fn answer(case: &str, input: &Input) -> Json {
        match (case.split('/').next(), input) {
            (Some("read"), Input::Text(input)) => read(input.text.as_bytes()),
            (Some("read"), Input::Hex(input)) => read(&unhex(&input.hex).unwrap()),
            (Some("silence"), Input::Silence(input)) => silent(input),
            _ => panic!("{case} is no kind of case this runner knows"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/claim"),
            "claim",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    /// A claim nobody watched is not silent, whatever its number.
    #[test]
    fn a_claim_that_was_never_seen_is_not_silent() {
        assert!(!Watch::new().is_silent(Fence::FIRST));
    }
}
