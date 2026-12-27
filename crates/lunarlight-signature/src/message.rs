//! HTTP message signatures, as RFC 9421 makes them: the signature base a
//! request or a response is signed over, the `Signature-Input` and
//! `Signature` fields a signature travels in, and what a receiver demands
//! of a signature it is shown.
//!
//! A signer builds an [`Input`] of the [`Component`]s it covers and its
//! parameters, signs the [`Input::base`] of the message with its key, and
//! sends the two [`Input::fields`]; [`Input::sign`] does the signing. A receiver finds the signature it
//! expects with [`Presented::find`], checks it [`meets`](Presented::meets)
//! its [`Demands`] now, and checks it with [`Presented::verify`] and the key
//! the signature's `keyid` names. Signing and checking go through the ports
//! of `lunarlight-crypto`, so the host chooses what signs.
//!
//! The base holds the values of the fields it covers, an `Authorization`
//! among them where one is covered, so it is handed out as a
//! [`Secret`](lunarlight_secret::Secret).
//!
//! A component's [`value`](Component::value) in a message, and a field's
//! [`combined`] value, are what the base holds of them: a receiver that
//! checks a `Content-Digest` against the body, or a sender that writes an
//! `ETag` it signs, reads the field as the signature covers it. Each is a
//! secret where a line of its field is one.
//!
//! Not every component RFC 9421 defines is derived: `@query-param`,
//! `@request-target` and the `sf` and `tr` parameters are refused as
//! unknown, so a signature over them is never checked over the wrong
//! bytes.

use std::fmt;

use lunarlight_http::Headers;
use lunarlight_secret::withheld::without_credentials;

mod component;
mod input;
mod presented;
mod sign;
pub(crate) mod target;

pub use component::{Component, combined};
pub use input::Input;
pub use presented::{Demands, Pick, Presented, Refused};
pub use sign::SignatureError;

/// The field naming what a signature covers.
pub const SIGNATURE_INPUT: &str = "signature-input";
/// The field carrying the signature.
pub const SIGNATURE: &str = "signature";
/// The most bytes of each signature field read where a receiver names no
/// other bound: a few signatures over some dozen components each.
pub const MOST_FIELD_BYTES: usize = 8192;

/// The request a signature is made over, or that a response answers.
///
/// Its `Debug` shows its target without its credentials.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// Its method, as it was sent.
    pub method: &'a str,
    /// Its target URI, whole: the scheme the request came in by, the host
    /// its `Host` or `:authority` named, and the path and query as they were
    /// sent.
    pub target: &'a str,
    /// Its fields.
    pub headers: &'a Headers,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("target", &without_credentials(self.target))
            .field("headers", &self.headers)
            .finish()
    }
}

/// The message a signature is made or checked over.
#[derive(Debug, Clone, Copy)]
pub enum Message<'a> {
    /// A request.
    Request(Request<'a>),
    /// A response.
    Response {
        /// Its status code.
        status: u16,
        /// Its fields.
        headers: &'a Headers,
        /// The request it answers, where a signature covers a part of it.
        request: Option<Request<'a>>,
    },
}

impl Message<'_> {
    /// The message's own fields.
    #[must_use]
    pub const fn headers(&self) -> &Headers {
        match self {
            Self::Request(request) => request.headers,
            Self::Response { headers, .. } => headers,
        }
    }
}

/// Why no signature base can be made of a message.
///
/// None holds a value of the message: a field may carry a credential, and
/// a target URI a token in its query.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BaseError {
    /// The message lacks a part the signature covers.
    Missing {
        /// The part's name.
        component: String,
    },
    /// A part's value holds a line break, which would forge a line of the
    /// base.
    Broken {
        /// The part's name.
        component: String,
    },
    /// The request's target is not an absolute URI with a host the URL
    /// Standard reads, its port is not one, or it holds user information.
    Target,
    /// A field asked for by key is not a dictionary.
    NotADictionary {
        /// The field's name.
        component: String,
    },
    /// A component is covered twice, which RFC 9421 forbids.
    Repeated {
        /// The part's name.
        component: String,
    },
    /// A parameter or a component is not one RFC 9651 can write, or a time
    /// is past what a field holds.
    Unwritable,
}

impl BaseError {
    /// The reason's kind, in `snake_case`, as a vector expects it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "missing",
            Self::Broken { .. } => "broken",
            Self::Target => "target",
            Self::NotADictionary { .. } => "not_a_dictionary",
            Self::Repeated { .. } => "repeated",
            Self::Unwritable => "unwritable",
        }
    }
}

impl fmt::Display for BaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { component } => {
                write!(
                    f,
                    "the message has no {component}, which the signature covers"
                )
            }
            Self::Broken { component } => write!(
                f,
                "the message's {component} holds a line break, so it cannot be signed"
            ),
            Self::Target => f.write_str(
                "the request's target is not an absolute URI with a host and no user information",
            ),
            Self::NotADictionary { component } => {
                write!(f, "the message's {component} is not a dictionary")
            }
            Self::Repeated { component } => {
                write!(f, "the signature covers {component} twice")
            }
            Self::Unwritable => f.write_str("a parameter cannot be written in a structured field"),
        }
    }
}

impl std::error::Error for BaseError {}

#[cfg(test)]
mod tests;
