//! The project `lunarlight-moth-cli`'s `new` writes for Fastly Compute,
//! `tests/starter/field-notes/`, built and run as cargo builds it: its
//! library, the same on every host, and its own tests, each from the file
//! `new` writes. Its `host` module and its program, which serve the
//! library, are written on `wasm32-wasip1` alone, where Compute runs them,
//! and where clippy builds them with the rest of this crate's targets.
//!
//! The files are the ones `new field-notes --host fastly` writes, which
//! that crate's tests hold each of to. The project's manifest is kept as
//! `Cargo.toml.txt`: a `Cargo.toml` there is a package of its own to cargo,
//! which would leave the directory out of this crate's package.

// The project's tests and its program name its library by the project's
// name, as a package's targets do.
extern crate self as field_notes;

/// The project's library, the same on every host, and its `host`
/// module, this host's.
#[cfg(test)]
#[path = "starter/field-notes/src/lib.rs"]
mod library;

#[cfg(test)]
pub use library::*;

/// The project's own tests.
#[cfg(test)]
#[path = "starter/field-notes/tests/api.rs"]
mod api;

/// The project's program, which nothing here runs: Fastly runs it for a
/// request.
#[cfg(test)]
#[allow(dead_code, reason = "a program's `main` is run by no test")]
#[path = "starter/field-notes/src/main.rs"]
mod program;
