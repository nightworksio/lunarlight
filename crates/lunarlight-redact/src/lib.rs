//! Layer 2, engines: removing credentials from text, JSON values and streams.
//!
//! When every project writes its own scrubber, the rules differ slightly and
//! a fix in one never reaches the others. This is the one engine: rules by
//! key, by the shape only a credential has, and by the exact secrets a
//! process holds. It is tested in both directions, against what must be
//! removed and against ordinary prose that must be left alone, because a
//! redactor that eats a diagnosis is as broken as one that leaks.
//!
//! The PHP and TypeScript implementations answer the same cases, in
//! `vectors/redact/`.
//!
//! TODO(P2.1): add the rules, with `Stream` and the redaction report. Nothing
//! is here yet.

#![forbid(unsafe_code)]
