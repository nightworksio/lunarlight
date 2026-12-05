//! The suite of every host that connects by itself, under a component host.

use std::process::Command;

#[test]
#[ignore = "it needs node and wasmtime"]
fn a_component_passes_the_suite_under_wasmtime() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/wasmtime.mjs");
    let ran = Command::new("node").arg(script).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let failed = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(said.trim(), "it conforms", "{failed}");
}
