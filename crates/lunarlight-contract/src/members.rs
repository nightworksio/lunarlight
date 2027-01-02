//! The members of the problem a body that is off its type is answered
//! with: what a contract describes on `422`, what each client reads, and
//! what a server that holds a body to its type writes.

/// The member of a problem that holds each place a body is off its type.
pub const ERRORS: &str = "errors";

/// The member of a problem that says whether a body is off at more places
/// than [`ERRORS`] holds.
pub const ERRORS_CUT: &str = "errors_cut";

/// The member of a place that holds its JSON Pointer in the body.
pub const POINTER: &str = "pointer";

/// The member of a place that holds the keyword it does not meet, or the
/// kind of the rule it breaks.
pub const REASON: &str = "reason";
