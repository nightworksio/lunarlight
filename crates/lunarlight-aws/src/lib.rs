//! Layer 2, engines: AWS Signature Version 4, and where each AWS service is
//! reached.
//!
//! Every AWS service takes a request signed with the caller's keys, and a
//! crate that reaches one through any [`Http`](lunarlight_http::Http)
//! needs no SDK if it can sign. A signature is computed over the request as
//! AWS writes it again, part by part, and a part written another way is a
//! refusal with no word of which part differed. So the signing is here,
//! once, held to the test suite AWS publishes for it.
//!
//! What is here:
//!
//! - [`Signer`], which signs a [`Request`](lunarlight_http::Request) for one
//!   service in one region under the [`Rules`] that service reads, and
//!   hands over the [`Signature`] with each step it is made from. It
//!   presigns a URL too, as [`Presign`] says: the signature in its query,
//!   for whoever sends it without the keys until it expires.
//! - [`Credentials`], every part a secret, read by the names the AWS SDKs
//!   read them by.
//! - [`Endpoint`], a service's URL in its region's partition or at a URL
//!   the caller names, and [`configured`], which reads the variables the
//!   SDKs read for one.
//! - [`Error`], why a request cannot be signed or a service reached.
//!
//! Nothing here reads a clock, the environment or the network: the caller
//! hands over the time, the variables and the client.
//!
//! The answers are shared with any other implementation in `vectors/aws/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod canonical;
mod credentials;
mod endpoint;
mod error;
#[cfg(feature = "problem")]
mod problem;
mod sign;

pub use credentials::{ACCESS_KEY_ID, Credentials, SECRET_ACCESS_KEY, SESSION_TOKEN};
pub use endpoint::{
    ENDPOINT_URL, Endpoint, IGNORE_CONFIGURED_ENDPOINT_URLS, REGION, configured, dns_suffix,
};
pub use error::Error;
pub use sign::{
    Escaping, MOST_EXPIRES, PathForm, Payload, Presign, Rules, Signature, Signer, TokenPlace,
    UNSIGNED_PAYLOAD,
};
