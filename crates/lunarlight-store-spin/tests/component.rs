//! The suite of every key-value store, and writers that race, in Spin.

use std::process::Command;

#[test]
#[ignore = "it needs node and spin"]
fn a_component_passes_the_suite_in_spin() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/spin.mjs");
    let mut node = Command::new("node");
    let ran = node.args([script, env!("CARGO_TARGET_TMPDIR")]);
    let ran = ran.output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let failed = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(said.trim(), "it conforms", "{failed}");
}
