//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! `fetch`, for Cloudflare Workers.
//!
//! A Worker has no socket to connect, only `fetch`, and `fetch` resolves
//! names itself. So this adapter cannot pin an address or a certificate, and
//! its outward check can only judge the host a URL spells. Its documentation
//! will say so, since a guarantee that holds on one host and not on another
//! has to be stated where it does not hold.
//!
//! TODO(P3.2): implement `lunarlight_http::Http` over `fetch`, from Herald's
//! wasm driver. Nothing is here yet.

#![forbid(unsafe_code)]
