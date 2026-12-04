//! Layer 2, engines: verifying that a webhook came from who it says.
//!
//! Every vendor signs its deliveries a little differently, and every
//! integration in Euclid and Herald carried its own verifier with its own
//! mistakes to make: a comparison that is not constant-time, a timestamp
//! nobody checks, a replay nobody notices. Here a vendor is a row in a
//! catalogue, and one verifier reads the row. A refusal says why, and never
//! which byte was wrong.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/webhook/`.
//!
//! TODO(P2.2): the generic schemes, then the vendor catalogue of SPEC 2.2.
//! Nothing is here yet.

#![forbid(unsafe_code)]
