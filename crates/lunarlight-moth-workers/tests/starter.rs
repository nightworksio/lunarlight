//! The project `lunarlight-moth-cli`'s `new` writes for Cloudflare Workers,
//! `tests/starter/field-notes/`, built and run as cargo builds it: its
//! library, the same on every host, and its own tests, each from the file
//! `new` writes. Its `host` module, which serves the library as a Worker,
//! is written on `wasm32-unknown-unknown` alone, where this crate's example
//! `starter` builds it into the Worker's module, with `serve!`.
//!
//! The files are the ones `new field-notes --host workers` writes, which
//! that crate's tests hold each of to. The project's manifest is kept as
//! `Cargo.toml.txt`: a `Cargo.toml` there is a package of its own to cargo,
//! which would leave the directory out of this crate's package.

// The project's tests name its library by the project's name, as a
// package's targets do.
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

#[cfg(test)]
mod written {
    #[test]
    fn the_workers_main_module_is_the_one_this_crate_ships() {
        let written = include_str!("starter/field-notes/worker.js");
        assert_eq!(written, lunarlight_moth_workers::ENTRY);
    }
}
