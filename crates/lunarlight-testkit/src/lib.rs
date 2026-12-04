//! Layer 4, proof: a fake for every port, and the conformance suites an
//! implementation of a port must pass.
//!
//! A fake that each project writes for itself drifts from the port it
//! stands in for. Here there is one fake per port, and one way to declare
//! the cases every implementation of a port must pass, so Herald's stores
//! and Lemonfiber's adapters can be held to their contracts by the same
//! mechanism.
//!
//! This crate is only ever a dev-dependency. `lunarlight-arch` fails the
//! build if a crate ships it.
//!
//! TODO(P3.3): fakes for the ports of layers 0 to 3, and the conformance
//! harness. Nothing is here yet.

#![forbid(unsafe_code)]
