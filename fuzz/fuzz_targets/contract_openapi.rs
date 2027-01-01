//! `lunarlight_contract` reads any text as an `OpenAPI` document, its own and
//! another writer's, without stopping the process, and writes what it read.
//!
//! A contract read from a document this crate writes is written in both
//! versions, and what is read back from either is written as the same text.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_contract::{Contract, Limits, Version};

fuzz_target!(|text: &str| {
    // A document of a few kilobytes holds every part there is, and the types
    // of one of a megabyte take the fuzzer its whole run.
    let limits = Limits::new().bytes(16 * 1024);
    let read = Contract::read_within(text, limits);
    let any = Contract::read_any_within(text, limits).map(|(contract, _)| contract);
    for contract in [read, any].into_iter().flatten() {
        for version in [Version::V3_1, Version::V3_2] {
            let written = contract.openapi_in(version, "Notes", "1.0.0");
            if let Ok(again) = Contract::read(&written) {
                assert_eq!(again.openapi_in(version, "Notes", "1.0.0"), written);
            }
        }
    }
});
