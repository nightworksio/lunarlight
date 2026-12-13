//! The suite of every key-value store, and writers that race, in Spin.

#[test]
#[ignore = "it needs node and spin"]
fn a_component_passes_the_suite_in_spin() {
    lunarlight_testkit::conforms_in_node!("tests/spin.mjs", env!("CARGO_TARGET_TMPDIR")).unwrap();
}
