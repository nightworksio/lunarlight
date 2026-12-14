//! A small application served as a Worker inside workerd: its requests, its
//! job, its queues, its workflow and the connections its Durable Object
//! holds.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn an_application_is_served_as_a_worker_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}
