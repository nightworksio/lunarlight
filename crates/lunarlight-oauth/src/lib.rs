//! Layer 2, engines: OAuth 2.0 token requests as values, and their answers
//! read.
//!
//! A service that is reached with a token asks for it at its token
//! endpoint, and every grant is a form posted there and a JSON object
//! answered. What differs between services is where the endpoint is and
//! which grant and proof it takes, which the caller knows.
//!
//! What is the same is written here once: the body, the client's proof, the
//! answer read with a refusal named and nothing it said repeated, and the
//! token held until shortly before it ends. The engine names no service's
//! address, reads no clock of its own and sends nothing by itself: the
//! caller hands over the endpoint, the clock and the client that sends.
//!
//! What is here:
//!
//! - [`Grant`], the grant a token is asked for with: client credentials,
//!   a refresh token, a JWT presented as the grant (RFC 7523), a token
//!   [`Exchange`] (RFC 8693), the authorization code with its PKCE
//!   verifier, a device's code (RFC 8628), or a grant of another type. [`Grant::request`] writes it as
//!   a [`Request`](lunarlight_http::Request) for the endpoint the caller
//!   names: its body in the order RFC 6749 lists the parameters in and the
//!   URL Standard's [`Encoding`], or in an order and an encoding the caller
//!   names, read within a bound the caller may narrow, and with the
//!   `User-Agent` it names. [`Grant::preview`] writes the same request with
//!   every credential left empty, as a [`Preview`] that is no request and
//!   that no client sends, for a caller that shows what it would send.
//! - [`Client`], the client it is asked for by, and how it proves it: its
//!   secret in Basic or in the body, or a JWT, such as one a CI job is
//!   given, that a federated credential trusts in place of a secret.
//!   A secret bound to hosts, as `lunarlight_secret` binds one, holds
//!   every request it is written into to them, in Basic and in the body
//!   alike: an endpoint on another host is not sent it.
//! - [`Assertion`], a JWT a client or a service account signs through the
//!   [`Signer`](lunarlight_crypto::Signer) port, its claims in the order
//!   RFC 7523 lists them or in one the caller names.
//! - [`Token`], an answer read: the access token and what came with it,
//!   each token a [`Secret`](lunarlight_secret::Secret), the body wiped once
//!   read. [`Held`] holds the access token until a margin before its end,
//!   by the [`Clock`](lunarlight_clock::Clock) it is handed, or a token the
//!   caller read until the instant it names, and answers whether it holds
//!   one at the clock's now or at an instant the caller gives.
//! - [`Authorization`], the URL a browser is sent to for a code, with its
//!   [`State`] and the challenge of its PKCE [`Verifier`] (RFC 7636), and
//!   [`callback`], the code it comes back with.
//! - [`DeviceAuthorization`], the request a device that has no browser
//!   makes for a code its user enters on another device, and [`Device`],
//!   the codes it is answered (RFC 8628). [`Polling`] reads each answer of
//!   the token endpoint until the user has answered, and how long the
//!   device waits before it asks again, longer where the service asks.
//! - [`Revocation`], a token revoked at the service that issued it once
//!   the client has no more use for it, and the answer read (RFC 7009).
//! - [`WellKnown`] and [`Metadata`]: where a service publishes what it
//!   is, and that read for the issuer that was asked (`OpenID` Connect
//!   Discovery 1.0, RFC 8414): every endpoint it names, or only those the
//!   caller names ([`Metadata::read_endpoints`]).
//! - [`ProviderMetadata`], that metadata fetched and kept, as the keys are
//!   below: so a provider out of reach for a while stops no sign-in, as
//!   the kept metadata is used until its last.
//! - [`ProviderKeys`], the keys an `OpenID` provider signs with (RFC 7517),
//!   fetched from the `jwks_uri` of its metadata through the
//!   [`Http`](lunarlight_http::Http) it is handed, and kept: one request at
//!   a time, a least time between two whoever asks, and the kept set used
//!   until its last while no other can be fetched.
//! - [`AccessTokens`], the JWT access tokens an API takes (RFC 9068): of
//!   the issuers it names, for its own audience, signed with an algorithm
//!   it allows by a key of [`ProviderKeys`], which are asked for a token
//!   that could pass alone. An ID token never passes for one.
//!   [`TokenForm`] is how one issuer writes its tokens where it does not
//!   write them as RFC 9068 does, named for that issuer alone, and refused
//!   where it cannot tell an ID token apart. [`Introspector`], its opaque
//!   ones, each asked after at its issuer (RFC 7662), and the answer, a
//!   refusal among them, kept for a short time under the token's hash.
//!   Either answers an [`AccessToken`], whom it is about and what it may
//!   do, or an [`AccessTokenError`], why it is not taken; one bound to a key is no
//!   bearer token, and is refused as that.
//! - [`ProtectedResource`], what an API says of itself (RFC 9728): the
//!   document it serves, which names the issuers of its tokens, and that
//!   read by a client for the API it asked. [`BearerChallenge`], the
//!   `WWW-Authenticate` a request without a good token is answered with
//!   (RFC 6750): its [`BearerFault`], the scope it needs and where that
//!   document is.
//! - [`Error`], why a request cannot be written or an answer gives nothing,
//!   with the [`Reason`] and, for a refusal, the code the service named it
//!   by; for a URL refused, its fault, and for metadata, the endpoint.
//!
//! Every URL a credential is sent to is `https`, or `http` to this machine
//! alone, unless the caller allows plain `http` to any host, for a service
//! on a network the caller trusts that serves no TLS. The caller allows it
//! with:
//!
//! - [`Grant::allowing_http`], [`DeviceAuthorization::allowing_http`],
//!   [`Revocation::allowing_http`] and [`Authorization::allowing_http`];
//! - [`Device::read_allowing_http`], [`WellKnown::url_allowing_http`] and
//!   [`Metadata::read_allowing_http`];
//! - [`Introspector::new_allowing_http`],
//!   [`ProtectedResource::new_allowing_http`] and
//!   [`ProtectedResource::read_allowing_http`].
//!
//! With the `problem` feature, which is off by default, an [`Error`] and an
//! [`AccessTokenError`] each explain themselves as a `lunarlight_problem::Problem`.
//!
//! With the `vendors` feature, which is off by default, `vendors` names the
//! addresses of the services most callers ask: the Microsoft identity
//! platform in each of Microsoft's clouds, for a tenant checked before it
//! is written into a path, Google, and GitHub, GitLab and Forgejo, on their
//! public hosts and on an instance of one's own, and what GitLab says of a
//! token it gave.
//!
//! It also has how Microsoft, Keycloak, Auth0 and Okta write the access
//! tokens of an API. All of it is kept apart from the engine, which takes it
//! like any other.
//!
//! The answers are shared with any other implementation in `vectors/oauth/`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod access;
mod address;
mod answer;
mod assertion;
mod authorization;
mod bearer;
mod client;
mod device;
mod discovery;
mod error;
mod form;
mod grant;
mod granted;
mod held;
mod introspection;
mod kept_metadata;
mod keys;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod pkce;
mod preview;
#[cfg(feature = "problem")]
mod problem;
mod refused;
mod resource;
mod revocation;
mod sending;
#[cfg(test)]
mod tables;
mod token;
mod token_form;
#[cfg(feature = "vendors")]
pub mod vendors;

pub use access::AccessTokens;
pub use assertion::Assertion;
pub use authorization::{Authorization, MOST_CALLBACK_BYTES, MOST_CALLBACK_FIELDS, callback};
pub use bearer::{BearerChallenge, BearerFault};
pub use client::{CLIENT_ASSERTION_TYPE, Client};
pub use device::{Device, DeviceAuthorization, Polling};
pub use discovery::{Metadata, WellKnown};
pub use error::{Error, Reason};
pub use form::Encoding;
pub use grant::{DEVICE_CODE, Exchange, Grant, JWT_BEARER, TOKEN_EXCHANGE, token_type};
pub use granted::AccessToken;
pub use held::Held;
pub use introspection::Introspector;
pub use kept_metadata::ProviderMetadata;
pub use keys::ProviderKeys;
pub use pkce::{DRAWN_BYTES, MOST_STATE_CHARS, MOST_VERIFIER_CHARS, State, Verifier};
pub use preview::Preview;
pub use refused::AccessTokenError;
pub use resource::ProtectedResource;
pub use revocation::Revocation;
pub use token::{MOST_ANSWER_BYTES, Token};
pub use token_form::TokenForm;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused token, or why none was had, into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
