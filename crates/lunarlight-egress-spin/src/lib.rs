//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! Spin's outbound HTTP.
//!
//! A Spin component sends through the host's `wasi:http`, which the host's
//! own allow-list also governs. This adapter is separate from the Workers
//! one because the two hosts share a target family and nothing else.
//!
//! TODO(P3.2): implement `lunarlight_http::Http` over Spin's outbound HTTP,
//! from Herald's Spin driver. Nothing is here yet.

#![forbid(unsafe_code)]
