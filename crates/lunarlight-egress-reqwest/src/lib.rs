//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! reqwest, for native hosts.
//!
//! This is where a runtime is allowed: reqwest brings tokio and hyper, which
//! is why the adapter is a crate of its own and `lunarlight-egress` is not
//! built on it. TLS is rustls, never OpenSSL, so a static musl build keeps
//! working.
//!
//! TODO(P3.1): implement `lunarlight_http::Http` over reqwest, from Herald's
//! native adapter. Nothing is here yet.

#![forbid(unsafe_code)]
