//! The shared vectors of `vectors/contract/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `read/…`: `input` is `{ "document" }`, an `OpenAPI` document of any
//!   writer as its text, which `Contract::read_any` reads, and may have
//!   `bytes`, the most of it read. `expect.ok` is
//!   `{ "operations", "types", "carrier", "skipped", "refused" }`: each
//!   operation kept, in the document's order, as `{ "name", "public" }`;
//!   the name of each type, in the order of the names; the credential's
//!   carrier as `{ "header", "bearer" }`, the header in lower case, or
//!   `null`; each part the contract does not hold, in the order it is
//!   met, as `{ "at", "kind" }`, its JSON Pointer and its reason; and the
//!   first of those parts the contract refused, as `{ "kind", "at" }`, or
//!   `null`. A document that is read as none is `expect.error`, the kind:
//!   `version` where it is of no version that is read, and `too_large`
//!   where it is longer than is read.

#[cfg(test)]
mod runner {
    use lunarlight_contract::{Contract, Limits, Operation, Skipped};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        document: String,
        bytes: Option<usize>,
    }

    fn read(input: Value) -> Value {
        let read: Read = serde_json::from_value(input).unwrap();
        let limits = match read.bytes {
            Some(bytes) => Limits::new().bytes(bytes),
            None => Limits::new(),
        };
        let (contract, skipped) = match Contract::read_any_within(&read.document, limits) {
            Ok(read) => read,
            Err(error) => return json!({ "error": error.kind() }),
        };
        let operations: Vec<Value> = contract
            .operations()
            .iter()
            .map(|operation: &Operation| {
                json!({ "name": operation.name(), "public": operation.is_public() })
            })
            .collect();
        let types: Vec<&str> = contract.types().map(|(name, _)| name).collect();
        let carrier = contract.carrier().map(
            |carrier| json!({ "header": carrier.header_name(), "bearer": carrier.is_bearer() }),
        );
        let parts: Vec<Value> = skipped
            .iter()
            .map(|part| json!({ "at": part.at(), "kind": part.kind() }))
            .collect();
        let refused = skipped
            .iter()
            .find_map(Skipped::error)
            .map(|error| json!({ "kind": error.kind(), "at": error.at() }));
        json!({ "ok": {
            "operations": operations,
            "types": types,
            "carrier": carrier,
            "skipped": parts,
            "refused": refused,
        } })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/contract"),
            "contract",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("read") => read(vector.input),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
