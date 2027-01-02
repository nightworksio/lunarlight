//! A small application served as a Worker inside workerd: its requests, its
//! job, its queues, its workflow and the connections its Durable Object
//! holds; the shared suite every host is held to, asked of its
//! application served as a Worker; and the alarm of an object that holds a
//! bot's session, and of one that holds an app's beside it.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in workerd"
)]
fn an_application_is_served_as_a_worker_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in workerd"
)]
fn the_shared_suite_is_answered_by_a_worker_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/conformance.mjs").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in workerd"
)]
fn an_alarm_begins_a_bot_s_session_only_where_none_runs() {
    lunarlight_testkit::conforms_in_node!("tests/gateway.mjs").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in workerd"
)]
fn an_app_s_session_is_held_by_an_object_and_hands_over_each_event_once() {
    lunarlight_testkit::conforms_in_node!("tests/slack.mjs").unwrap();
}
