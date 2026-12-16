//! The shared suite every host is held to, asked of its application served
//! natively.

#[test]
#[ignore = "it needs node"]
fn the_shared_suite_is_answered_by_a_native_process() {
    lunarlight_testkit::conforms_in_node!("tests/conformance.mjs").unwrap();
}
