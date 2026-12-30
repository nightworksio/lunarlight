//! The shared suite every host is held to, asked of the one module this crate
//! serves, in Node and inside workerd, and what this host adds asked of it in
//! Node; and Node's server, over an application that stands in for the
//! module.

#[test]
#[ignore = "it needs node and wasm-bindgen"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in Node"
)]
fn the_module_is_served_in_node_and_answers_the_shared_suite() {
    lunarlight_testkit::conforms_in_node!("tests/node.mjs").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node serves the application in workerd"
)]
fn the_same_module_is_served_as_a_worker_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}

#[test]
#[ignore = "it needs node"]
#[expect(clippy::disallowed_types, reason = "node runs the server node.js is")]
fn node_s_server_hands_on_only_what_is_a_request_of_fetch() {
    lunarlight_testkit::conforms_in_node!("tests/server.mjs").unwrap();
}
