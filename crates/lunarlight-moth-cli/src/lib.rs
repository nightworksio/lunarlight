//! Moth's commands: the same application built as a command-line program,
//! for migrations, administration and a tool's own commands.
//!
//! It is a tool that drives an application, so it stands on the hosts'
//! line: it names `moth`, the components and the feature crates whose
//! commands it runs, the migrations of `moth-sql` among them. It is a core
//! crate all the same, so it builds for both wasm32 targets and reaches no
//! runtime. The one outside crate its row in the architecture table lists
//! is `clap`, which reads the command line.
//!
//! The crate is empty: it is TODO's P10.13.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
