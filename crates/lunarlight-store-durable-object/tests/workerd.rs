//! The suite of every SQL database, inside workerd: in the object, and from a
//! Worker through a stub of it. And the two of them of two versions, as a
//! rollout has them meet.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn a_durable_object_passes_the_suite_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn a_durable_object_reached_from_a_worker_passes_the_suite_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs", "reached").unwrap();
}

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn a_worker_and_an_object_of_two_versions_read_each_other() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs", "crossed").unwrap();
}
