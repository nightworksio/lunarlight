//! Layer 4, proof: one report format for the checks a project runs on its
//! own setup.
//!
//! `herald doctor`, Lemonfiber's checks, Beatrax's doctor and `euclid
//! doctor` each invented a finding and a way to print it. Here a check
//! answers a `Finding` that says what was found, what it means and what to
//! do, and a report of findings renders as text, as JSON against a published
//! schema, or as GitHub annotations.
//!
//! TODO(P3.5): the `Check` trait, `Finding`, `Report` and the three
//! renderers, from Herald's doctor. Nothing is here yet.

#![forbid(unsafe_code)]
