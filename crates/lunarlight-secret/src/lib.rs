//! Layer 0, base: secret values and the port they are read through.
//!
//! A token that reaches a log is a token that has to be rotated, and it gets
//! there through a derived `Debug` nobody thought about. So a credential is
//! held in a type whose `Debug` and `Display` print a marker instead of the
//! value, whose memory is zeroed when it is dropped, and whose value leaves
//! only through an explicit `expose`. Every other component that carries a
//! credential carries it in one of these types, which is why this crate is in
//! the lowest layer and depends on no other component.
//!
//! TODO(P1.1): lift `Secret`, `SecretText`, `REDACTED`, the `Secrets` port and
//! `EnvSecrets` from Herald, and `withheld` from Lemonfiber. Nothing is here
//! yet.

#![forbid(unsafe_code)]
