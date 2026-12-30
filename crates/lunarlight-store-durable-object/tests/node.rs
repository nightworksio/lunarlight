//! The suite of every SQL database, in Node, over the storage of an object
//! made of Node's own SQLite, which `lunarlight-store-js`'s
//! `tests/workers.js` makes: in the object, and from a Worker through a stub
//! of it, and the two of them of two versions, as a rollout has them meet.
//! It is what the module for a Worker runs inside workerd, run by
//! wasm-bindgen-test-runner. So a build with no workerd holds the binding
//! to the port, and mutation testing runs each mutant against these
//! (`.cargo/mutants-wasm.toml`), as it cannot run each inside workerd in its
//! time. `workerd.rs` runs the same inside workerd, over objects themselves.

// A `wasm_bindgen_test` is a test that clippy does not tell from other code,
// so the crate says it is one.
#![cfg(test)]
#![cfg(all(target_family = "wasm", target_os = "unknown"))]

#[path = "../examples/durable_object_worker.rs"]
mod example;

use js_sys::{Array, Function, Promise, Reflect};
use lunarlight_testkit::hosted::CONFORMS;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};
use wasm_bindgen_test::wasm_bindgen_test;

#[wasm_bindgen(module = "/tests/crossed.mjs")]
extern "C" {
    /// What fails where the object of `kept` is asked by a Worker of
    /// another version, and `reads` is answered by objects of another.
    fn crossed(kept: &JsValue, reads: &Function, conforms: &str) -> Promise;
}

/// What the function `name` of `workers.js` makes of `given`.
fn made(name: &str, given: &[&JsValue]) -> JsValue {
    let fakes = js_sys::eval(include_str!("../../lunarlight-store-js/tests/workers.js")).unwrap();
    let make: Function = Reflect::get(&fakes, &name.into()).unwrap().unchecked_into();
    let given: Array = given.iter().copied().collect();
    make.apply(&fakes, &given).unwrap()
}

/// How an object's class hands what a Worker asked to the object's storage.
type Answering = Closure<dyn Fn(JsValue, JsValue) -> JsValue>;

/// A namespace of objects, each with storage of its own, whose class
/// answers as the example's does; and what answers for it, which lives as
/// long as the namespace is asked.
fn namespace() -> (JsValue, Answering) {
    let answering =
        Answering::new(|storage: JsValue, asked: JsValue| example::worker::answer(storage, &asked));
    (made("namespace", &[answering.as_ref()]), answering)
}

#[wasm_bindgen_test]
async fn a_durable_object_passes_the_suite_in_node() {
    let storage = made("storage", &[]);
    assert_eq!(example::worker::conformance(storage).await, CONFORMS);
}

#[wasm_bindgen_test]
async fn a_durable_object_reached_from_a_worker_passes_the_suite_in_node() {
    let (namespace, _answering) = namespace();
    assert_eq!(example::worker::reached(namespace).await, CONFORMS);
}

#[wasm_bindgen_test]
async fn a_worker_and_an_object_of_two_versions_read_each_other_in_node() {
    let (namespace, _answering) = namespace();
    let reads = Closure::<dyn Fn(JsValue, JsValue, JsValue, Array) -> Promise>::new(
        |older, failing, later, misnamed| {
            future_to_promise(async move {
                let said = example::worker::reads(older, failing, later, misnamed).await;
                Ok(said.into())
            })
        },
    );
    let conforms = example::worker::conforms();
    let crossed = crossed(&namespace, reads.as_ref().unchecked_ref(), &conforms);
    let said = JsFuture::from(crossed).await.unwrap();
    assert_eq!(said.as_string().as_deref(), Some(CONFORMS));
}
