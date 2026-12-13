//! The suite of every host that connects by itself, inside workerd.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn fetch_passes_the_suite_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}
