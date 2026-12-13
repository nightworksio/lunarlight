//! The suite of every SQL database, inside workerd: in the object, and from a
//! Worker through a stub of it.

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
