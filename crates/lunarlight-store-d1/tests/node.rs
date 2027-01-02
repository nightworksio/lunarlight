//! The suites of every SQL database and of a key-value store kept in a
//! table of one, in Node, over a D1 made of Node's own SQLite, which
//! `lunarlight-store-js`'s `tests/workers.js` makes: what the module for a
//! Worker runs inside workerd, run by wasm-bindgen-test-runner. So a build
//! with no workerd holds the binding to the port, and mutation testing runs
//! each mutant against these (`.cargo/mutants-wasm.toml`), as it cannot run
//! each inside workerd in its time. `workerd.rs` runs the same inside
//! workerd, over D1 itself.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

#[path = "../examples/d1_worker.rs"]
mod example;

use js_sys::{Function, Reflect};
use lunarlight_testkit::hosted::CONFORMS;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;

/// The function `name` of `value`, called on it.
fn called(value: &JsValue, name: &str) -> JsValue {
    let function: Function = Reflect::get(value, &name.into()).unwrap().unchecked_into();
    function.call0(value).unwrap()
}

#[wasm_bindgen_test]
async fn d1_passes_the_suites_in_node() {
    let fakes = js_sys::eval(include_str!("../../lunarlight-store-js/tests/workers.js")).unwrap();
    let database = called(&fakes, "d1");
    let session = called(&database, "withSession");
    let said = example::worker::conformance(database, session).await;
    assert_eq!(said, CONFORMS);
}
