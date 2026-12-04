//! Tooling, outside the layers: the rules of Lunarlight's workspace, held
//! over its dependency graph and its sources.
//!
//! A rule that is only written down is kept until the first deadline. Each
//! rule in AGENTS.md is therefore a function here that names every place the
//! workspace breaks it, and a test that fails while any place is named:
//!
//! - [`graph`] reads what `cargo metadata` describes: the layering, the
//!   runtimes a core crate may not reach, and the crates that are only ever
//!   an optional or a development dependency.
//! - [`manifests`] reads every crate's `Cargo.toml`, and what lies beside
//!   it: a dependency declared outside `[workspace.dependencies]`, and a
//!   `clippy.toml` of a crate's own that the table does not allow.
//! - [`source`] reads every `src/` as tokens: lint suppressions, the ways
//!   library code may not stop the process, `unsafe`, and a derive that
//!   would print a credential.
//! - [`vectors`] reads the shared test vectors, so every implementation is
//!   handed files of one format.
//! - [`runners`] reads the Rust runner of each component's vectors, and the
//!   build script beside it, so no vector is passed over for not being
//!   listed or for having just been added.
//!
//! [`table`] is the one place the facts live. This crate is no component:
//! nothing depends on it, and it is built for no wasm target.

#![forbid(unsafe_code)]

pub mod graph;
pub mod manifests;
pub mod runners;
pub mod source;
pub mod table;
pub mod vectors;
pub mod workspace;

pub use workspace::{ReadError, Workspace};
