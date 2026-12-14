//! The suite of every key-value store, in Deno.

use std::process::Command;

use lunarlight_testkit::hosted::conforms;

#[test]
#[ignore = "it needs deno and wasm-bindgen"]
fn deno_kv_passes_the_suite_in_deno() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/deno.mjs");
    let deno = Command::new("deno")
        .args(["run", "--allow-all", "--unstable-kv", script])
        .output();
    conforms(deno).unwrap();
}
