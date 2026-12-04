//! Layer 3, edges: the policy an outbound request must pass before any
//! client sends it.
//!
//! A URL that a user or a remote service supplied can point at the inside of
//! the network: a metadata endpoint, a loopback admin port, a private
//! address spelled as a decimal number. The policy resolves a name once,
//! refuses the request if any address is internal, and writes the addresses
//! it checked onto the request, so the client connects to what was checked
//! and to nothing else. It also carries the timeouts, the body ceiling, the
//! certificate pins and the redirect rule.
//!
//! This crate decides and sends nothing. A runtime adapter
//! (`lunarlight-egress-reqwest`, `-fetch`, `-spin`) sends, so this crate
//! still builds for wasm32.
//!
//! TODO(P3.1): lift `Policy` from Herald's outbound port, and `outward` and
//! `pins` from Lemonfiber. Nothing is here yet.

#![forbid(unsafe_code)]
