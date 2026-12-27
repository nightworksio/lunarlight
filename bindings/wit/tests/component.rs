//! The component under a component host: it is built, composed with the
//! vectors' own (`tests/vectors`) and run.

#[test]
#[ignore = "it needs node, wac and wasmtime"]
#[expect(
    clippy::disallowed_types,
    reason = "node builds the component and runs it under wasmtime"
)]
fn the_component_answers_every_vector_under_wasmtime() {
    lunarlight_testkit::conforms_in_node!("tests/wasmtime.mjs").unwrap();
}
