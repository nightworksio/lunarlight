//! Layer 1, values: a problem that says what happened, what it means and
//! what to do about it.
//!
//! An error that only names itself sends its reader to the source code. A
//! `Problem` cannot be built without its three explanations, so one that
//! explains nothing does not exist. Its code comes from a registry the
//! calling project declares: Lunarlight registers no codes of its own, so no
//! project's code space is decided here. It is always opt-in. A component
//! converts its own error into a `Problem` only behind a feature that is off
//! by default.
//!
//! TODO(P1.4): lift `Problem`, the `codes!` macro, `retry` and `plural` from
//! Lemonfiber's error crate, with RFC 9457 serialisation. Nothing is here
//! yet.

#![forbid(unsafe_code)]
