//! The suite of every host that connects by itself, inside workerd.

use std::process::Command;

#[test]
#[ignore = "it needs node, wasm-bindgen and Miniflare, which LUNARLIGHT_MINIFLARE is the directory of"]
fn fetch_passes_the_suite_inside_workerd() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/workerd.mjs");
    let ran = Command::new("node").arg(script).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let failed = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(said.trim(), "it conforms", "{failed}");
}
