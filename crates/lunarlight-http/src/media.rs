//! The media types a service and its client agree on, by name.
//!
//! Two, because these are the two every JSON API answers with: what was asked
//! for, and why it was refused.

/// The media type of a JSON body, asked for or answered.
pub const JSON: &str = "application/json";

/// The media type of a refusal written as a problem document (RFC 9457).
pub const PROBLEM: &str = "application/problem+json";
