//! Layer 4, proof: recording HTTP exchanges to a file with the secrets
//! scrubbed, and replaying them.
//!
//! A test against a real service is slow and needs a credential. A recording
//! of one is neither, provided the credential never reaches the file. The
//! recorder writes through `redact`, and refuses to write at all if a secret
//! it knows of survives the scrubbing. The file format is versioned and has
//! a JSON Schema, because Sentinel stores it and the PHP and TypeScript
//! packages read it.
//!
//! TODO(P3.4): lift `Recorder`, `Replay` and `Ids` from Herald's fixtures,
//! and freeze version 1 of the schema. Nothing is here yet.

#![forbid(unsafe_code)]
