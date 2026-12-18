//! The adapter's checks, in a component Spin serves over a model server of
//! the test's own.

#[test]
#[ignore = "it needs node and spin"]
fn a_component_asks_spin_s_models_through_the_adapter() {
    lunarlight_testkit::conforms_in_node!("tests/spin.mjs", env!("CARGO_TARGET_TMPDIR")).unwrap();
}
