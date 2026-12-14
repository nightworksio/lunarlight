//! Moth's auth: bearer tokens checked by `token`, sign-in by OAuth and
//! OpenID Connect through `oauth` and `webhook`'s ID tokens, passkeys through
//! `webauthn`, and sessions in a cookie of `http`'s, with a CSRF check on
//! every request that changes something.
//!
//! Each is a component's work, wired into the pipeline here. A feature crate
//! is a part an application may leave out, so it names `moth` and the
//! components and no other feature crate, builds for both wasm32 targets,
//! and reaches no runtime. Its row in the architecture table lists no
//! outside crate.
//!
//! The crate is empty: it is TODO's P10.15.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]
