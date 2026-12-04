//! Layer 0, base: the port a component draws random bytes through.
//!
//! A webhook id, a nonce and a fake identifier all need randomness, and each
//! host supplies it differently: the operating system natively, the Web
//! Crypto API in a Worker. The port lets a component ask for bytes without
//! knowing which host it is on, and lets a test supply bytes it chose.
//!
//! TODO(P1.2): lift `Random` from Lemonfiber's ports, backed by `getrandom`.
//! Nothing is here yet.

#![forbid(unsafe_code)]
