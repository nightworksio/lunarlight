//! Layer 4, proof: a fake for every port, and the conformance suites an
//! implementation of a port must pass.
//!
//! A fake that each project writes for itself drifts from the port it stands
//! in for. Here there is one fake per port, and one way to declare the cases
//! every implementation of a port must pass, so stores and adapters of any
//! kind can be held to their contracts by the same mechanism.
//!
//! What is here:
//!
//! - [`conformance`], which declares a suite and runs it, with the suites of the
//!   ports that have one.
//! - [`FakeKv`], a key-value store in memory.
//!
//! This crate is only ever a dev-dependency. `lunarlight-arch` fails the
//! build if a crate ships it.
//!
//! A crate whose port is faked here tests with the fake from `tests/`, not from
//! a unit test. Cargo builds a crate a second time for its own unit tests, and
//! the port there is another type than the one the fake implements.
//!
//! TODO(P3.3): fakes for the other ports of layers 0 to 3.

#![forbid(unsafe_code)]

pub mod conformance;
mod kv;

#[cfg(test)]
mod testing;

pub use kv::FakeKv;
