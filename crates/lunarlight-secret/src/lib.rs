//! Layer 0, base: secret values and the port they are read through.
//!
//! A token that reaches a log is a token that has to be rotated, and it gets
//! there through a derived `Debug` nobody thought about. So a credential is
//! held in a type whose `Debug`, `Display` and `Serialize` write a marker
//! instead of the value, whose memory is zeroed when it is dropped, and
//! whose value leaves only through an explicit `expose`. Every other
//! component that carries a credential carries it in one of these types,
//! which is why this crate is in the lowest layer and depends on no other
//! component.
//!
//! What is here:
//!
//! - [`Secret`], one value, and [`SecretText`], a text with secrets in it,
//!   such as a URL or a header value. [`REDACTED`] is what either shows in
//!   place of a value.

#![forbid(unsafe_code)]

mod secret;
mod text;

pub use secret::{REDACTED, Secret};
pub use text::{SecretText, Segment};
