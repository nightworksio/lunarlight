//! The project `lunarlight-moth-cli`'s `new` writes for AWS Lambda,
//! `tests/starter/field-notes/`, built and run as cargo builds it: its
//! library, the same on every host, the host it serves the library on, its
//! program and its own tests, each from the file `new` writes, so the
//! starter builds against this host as it is.
//!
//! The files are the ones `new field-notes --host lambda` writes, which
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

/// The project's program, which nothing here runs: it serves until
/// Lambda's runtime API is gone.
#[cfg(test)]
#[allow(
    dead_code,
    clippy::disallowed_methods,
    clippy::print_stderr,
    reason = "a program's `main` reads its own environment and writes why it ended, and is run by no test"
)]
#[path = "starter/field-notes/src/main.rs"]
mod program;

#[cfg(test)]
mod written {
    #[test]
    fn the_function_ends_where_it_runs_on_no_lambda() {
        let ended = field_notes::host::served(|_| None);
        assert_eq!(ended.kind(), "not_lambda");
    }
}
