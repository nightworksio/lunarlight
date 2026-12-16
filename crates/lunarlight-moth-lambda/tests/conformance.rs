//! The shared suite every host is held to, asked of its application as a
//! Lambda function, in Lambda's runtime interface emulator.

#[test]
#[ignore = "it needs node, aws-lambda-rie, and DynamoDB Local, which LUNARLIGHT_TEST_DYNAMODB is the host and port of"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs the function in Lambda's runtime interface emulator"
)]
fn the_shared_suite_is_answered_by_a_function_in_lambda_s_emulator() {
    lunarlight_testkit::conforms_in_node!("tests/conformance.mjs").unwrap();
}
