//! The suite of every SQL database, inside workerd.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn d1_passes_the_suite_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}
