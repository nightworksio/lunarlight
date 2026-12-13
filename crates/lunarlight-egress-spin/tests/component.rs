//! The suite of every host that connects by itself, under a component host.

#[test]
#[ignore = "it needs node and wasmtime"]
fn a_component_passes_the_suite_under_wasmtime() {
    lunarlight_testkit::conforms_in_node!("tests/wasmtime.mjs").unwrap();
}
