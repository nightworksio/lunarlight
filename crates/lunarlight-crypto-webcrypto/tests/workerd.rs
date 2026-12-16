//! The suites every implementation of the crypto ports passes, and every
//! case of crypto's vectors of the ports, inside workerd, through its
//! WebCrypto.

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
#[expect(
    clippy::disallowed_types,
    reason = "node runs the suites and the vectors in workerd"
)]
fn webcrypto_passes_the_suites_and_the_vectors_inside_workerd() {
    lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
}
