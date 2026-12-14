//! Moth's workflows: steps that survive a restart, each run once and its
//! answer kept.
//!
//! On a host without workflows of its own the steps are held by the store's
//! lease, and on Cloudflare Workers by Cloudflare's Workflows. A feature
//! crate is a part an application may leave out, so it names `moth` and the
//! components and no other feature crate, builds for both wasm32 targets,
//! and reaches no runtime. Its row in the architecture table lists no
//! outside crate.
//!
//! The crate is empty: it is TODO's P10.19.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
