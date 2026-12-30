//! The shared suite every host is held to, asked of its application as a
//! component served by `wasmtime serve`, which gives nothing of a
//! platform's own: a component that imported anything more would not be
//! served at all.

#[test]
#[ignore = "it needs node and wasmtime"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the component with wasmtime"
)]
fn the_shared_suite_is_answered_by_a_component_wasmtime_serves() {
    lunarlight_testkit::conforms_in_node!("tests/wasmtime.mjs").unwrap();
}
