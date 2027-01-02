//! The component under a component host: it is built, composed with the
//! vectors' own (`tests/vectors`) and run.

use std::time::Duration;

/// How long it may say nothing: each text of redact's vectors is streamed cut
/// at every byte, and they are one test of the suite.
const SILENT: Duration = Duration::from_mins(5);

/// How long it may run, two builds among it.
const WHOLE: Duration = Duration::from_mins(10);

#[test]
#[ignore = "it needs node, wac and wasmtime"]
#[expect(
    clippy::disallowed_types,
    reason = "node builds the component and runs it under wasmtime"
)]
fn the_component_answers_every_vector_under_wasmtime() {
    lunarlight_testkit::conforms_in_node!(within(SILENT, WHOLE), "tests/wasmtime.mjs").unwrap();
}
