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
//!   for whoever sends it without the keys until it expires. [`Unkeyed`],
//!   a signer with no keys, writes a [`Preview`] of either with every
//!   credential left empty, for a caller that shows what it would send;
//!   it is no request, so no client sends it.
//! - [`Credentials`], every part a secret, read by the names the AWS SDKs
//!   read them by.
//! - [`provide`]: where credentials come from, asked again before each
//!   signature, as [`Provide`] answers them, each [`Dated`] with the time it
//!   expires at. [`Kept`] holds what a provider answered until a margin
//!   before then. The providers read the keys the variables hold, ask a
//!   container's endpoint as ECS and EKS serve one, or ask STS for the
//!   credentials of a role with a token of a web identity, each through
//!   any [`Http`](lunarlight_http::Http), and [`Configured`] is the one the
//!   variables name, chosen as the SDKs choose.
//! - [`Endpoint`], a service's URL in its region's partition or at a URL
//!   the caller names, and [`configured`], which reads the variables the
//!   SDKs read for one, and [`configured_region`], which reads the region
//!   as they do. A given URL is `https://`, or plain HTTP to this machine
//!   alone; [`Endpoint::private`] reaches a host of a private network over
//!   plain HTTP, as the caller's own choice.
//! - [`is_region`], whether a setting names a region as AWS writes one,
//!   which a signer and a region's endpoint take alone.
//! - [`Error`], why a request cannot be signed or a service reached.
//! - [`protocol`]: AWS's JSON protocols, as every client of a JSON service
//!   shares them: the request an action is, with
//!   [`json_request`](protocol::json_request), and the name of the error a
//!   refusal answers with, read by [`error_name`](protocol::error_name)
//!   under one alphabet and one bound, with the names that say to ask
//!   again later, [`THROTTLED`](protocol::THROTTLED).
//! - [`secrets`]: a secret asked for from Secrets Manager with
//!   [`GetSecretValue`](secrets::GetSecretValue), and the answer read into
//!   its value, or the named values it holds, each a `Secret`, the body it
//!   came in wiped once it is read. A refusal is told by its status and its
//!   error's type, and what Secrets Manager said is quoted withheld.
//! - [`s3`]: an object of S3's, or of a service that speaks its API, read
//!   whole within a bound, asked after, written whole, written only where
//!   the key holds nothing and taken away, each a request to sign and an
//!   answer read, with a key that is not there told from a bucket that is
//!   not and a refusal named by its code. The keys of a bucket are named
//!   in the order of their bytes, below a prefix and after a key, each
//!   read whatever bytes it holds, and a listing that is not whole is
//!   refused. One too large to be held whole is put in parts, joined into the
//!   object at once, and the uploads nobody finished are named; and it is
//!   read a piece at a time, each piece of the version the first was. A
//!   [`PostForm`](s3::PostForm) lets a browser put one object
//!   without the keys, held to a size, a media type and a checksum by a
//!   policy that [`Signer::policy`] signs.
//! - [`lambda`]: the request a Lambda function URL or an API Gateway HTTP
//!   API hands a function in payload 2.0, read with its cookies joined into
//!   its `cookie` header again, and written back; and a response written as
//!   the payload a function answers with, each `Set-Cookie` in `cookies`.
//!
//! Nothing here reads a clock, the environment or the network: the caller
//! hands over the time, the variables, the secrets and the client. A secret is read as
//! this, signed with the role's credentials and sent through any client:
//!
//! ```
//! use lunarlight_aws::secrets::{self, GetSecretValue, SecretValue};
//! use lunarlight_aws::{Credentials, Endpoint, Signer, configured};
//! use lunarlight_http::{Headers, Response};
//! use lunarlight_secret::Secret;
//!
//! let vars = |_: &str| None::<String>;
//! let given = configured(secrets::SERVICE_ID, vars);
//! let endpoint = Endpoint::resolved(secrets::SERVICE, "eu-west-1", given.as_deref())?;
//! let keys = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"));
//! let signer = Signer::new(keys, "eu-west-1", secrets::SERVICE)?;
//! let asked = GetSecretValue::new("app").expect("a name AWS takes");
//! let request = signer.sign(asked.request(&endpoint), "2026-12-10T12:00:00Z".parse()?)?;
//! # let _ = request;
//!
//! // What the client answered:
//! let answer = Response::new(200, Headers::new(), r#"{"Name":"app","SecretString":"{\"TOKEN\":\"t\"}"}"#);
//! let values = SecretValue::read(answer).expect("a secret's value").values().expect("an object");
//! assert_eq!(values["TOKEN"].expose(), "t");
//! assert_eq!(format!("{:?}", values["TOKEN"]), "[REDACTED:TOKEN]");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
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
mod json;
pub mod lambda;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
pub mod protocol;
pub mod provide;
pub mod s3;
pub mod secrets;
mod sign;
mod xml;

pub use credentials::{ACCESS_KEY_ID, Credentials, SECRET_ACCESS_KEY, SESSION_TOKEN};
pub use endpoint::{
    DEFAULT_REGION, ENDPOINT_URL, Endpoint, IGNORE_CONFIGURED_ENDPOINT_URLS, NoRegion, REGION,
    configured, configured_region, dns_suffix, shown_endpoint,
};
pub use error::{Error, MOST_REGION, is_region};
pub use provide::{
    Configured, CredentialsError, CredentialsKind, Dated, DynProvide, Kept, Provide,
};
pub use sign::{
    Escaping, MOST_EXPIRES, PathForm, Payload, Presign, Preview, Rules, SIGNATURE, Signature,
    Signer, TokenPlace, UNSIGNED_PAYLOAD, Unkeyed,
};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a request
/// to AWS cannot be signed, or a service of AWS's cannot be reached or read
/// into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
