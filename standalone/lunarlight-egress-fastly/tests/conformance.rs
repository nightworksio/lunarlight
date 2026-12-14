//! The suite of every host that connects by itself, in Fastly's local runtime.

#![cfg(not(target_family = "wasm"))]

#[test]
#[ignore = "it needs node and Viceroy"]
fn a_compute_program_passes_the_suite_in_viceroy() {
    lunarlight_testkit::conforms_in_node!("tests/viceroy.mjs").unwrap();
}
