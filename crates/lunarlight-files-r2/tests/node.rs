//! The suites every implementation of the files port passes, in Node, over
//! a bucket kept in memory, which `bucket.js` makes: what the module for a
//! Worker runs inside workerd, run by wasm-bindgen-test-runner. So a build
//! with no workerd holds the binding to the port, and mutation testing runs
//! each mutant against these (`.cargo/mutants-wasm.toml`), as it cannot run
//! each inside workerd in its time. `workerd.rs` runs the same inside
//! workerd, over R2 itself.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

#[path = "../examples/r2_worker.rs"]
mod example;

use js_sys::Function;
use lunarlight_testkit::hosted::CONFORMS;
use wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen_test]
async fn r2_passes_the_suites_in_node() {
    let make: Function = js_sys::eval(include_str!("bucket.js"))
        .unwrap()
        .unchecked_into();
    let bucket = make.call0(&make).unwrap();
    assert_eq!(example::worker::conformance(bucket).await, CONFORMS);
}
