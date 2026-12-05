//! The suite of every key-value store, in Deno.

use std::process::Command;

#[test]
#[ignore = "it needs deno and wasm-bindgen"]
fn deno_kv_passes_the_suite_in_deno() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/deno.mjs");
    let mut deno = Command::new("deno");
    let ran = deno.args(["run", "--allow-all", "--unstable-kv", script]);
    let ran = ran.output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let failed = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(said.trim(), "it conforms", "{failed}");
}
