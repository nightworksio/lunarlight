//! The shared suite every host is held to, asked of its application served
//! as a Function app's custom handler.

#![cfg(test)]

#[test]
#[ignore = "it needs node"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in a process of its own"
)]
fn the_shared_suite_is_answered_by_the_custom_handler() {
    lunarlight_testkit::conforms_in_node!("tests/conformance.mjs").unwrap();
}
