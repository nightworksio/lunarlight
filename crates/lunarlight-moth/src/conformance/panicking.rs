//! The handler of `GET /panicking`, which panics, so the suite can hold a
//! host to catching a panic without showing what it said.
//!
//! Stopping the process is its purpose, so this file alone of the crate
//! is one its row in the architecture table lets stop it. It asserts on a
//! value it is handed rather than calling `panic!`, which the workspace's
//! lints deny in every crate's shipped code, and the application hands it
//! one the compiler cannot see through.

/// Panics unless `holds`, which is what the suite asks of it, saying a
/// password that neither the answer nor the log may show.
pub(super) fn panicking(holds: bool) -> &'static str {
    assert!(holds, "the suite asks for a panic, password=hunter2");
    "calm"
}
