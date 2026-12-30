//! What a token request, a device authorization and a revocation share:
//! each is a form posted to an endpoint as a client, held to the same
//! settings and written as a request or a preview, so each class answers
//! them through the one trait here.

use ext_php_rs::prelude::*;
use lunarlight_oauth::{Client, Error};

use super::{Encoding, OAuthError, Preview, number_of};
use crate::http::Request;
use crate::steps::Steps;

/// A form the crate posts, with the settings every one of them takes.
pub(super) trait Posted: Clone {
    /// It, to an endpoint that may be plain `http` to any host.
    fn allowing_http(self) -> Self;
    /// It, writing its parameters in `names`' order.
    fn order(self, names: &[&str]) -> Self;
    /// It, written in `encoding`.
    fn encoding(self, encoding: lunarlight_oauth::Encoding) -> Self;
    /// It, reading at most `bytes` of the answer.
    fn within(self, bytes: usize) -> Self;
    /// It, naming its `User-Agent`.
    fn identified(self, agent: &str) -> Self;
    /// The request it is at `endpoint`, as `client`.
    fn request(&self, endpoint: &str, client: &Client) -> Result<lunarlight_http::Request, Error>;
    /// The same, with every credential left empty.
    fn preview(&self, endpoint: &str, client: &Client) -> Result<lunarlight_oauth::Preview, Error>;
}

/// Makes each of the crate's forms a [`Posted`], by its own methods.
macro_rules! posted {
    ($($posted:ty),+) => {$(
        impl Posted for $posted {
            fn allowing_http(self) -> Self {
                <$posted>::allowing_http(self)
            }

            fn order(self, names: &[&str]) -> Self {
                <$posted>::order(self, names)
            }

            fn encoding(self, encoding: lunarlight_oauth::Encoding) -> Self {
                <$posted>::encoding(self, encoding)
            }

            fn within(self, bytes: usize) -> Self {
                <$posted>::within(self, bytes)
            }

            fn identified(self, agent: &str) -> Self {
                <$posted>::identified(self, agent)
            }

            fn request(
                &self,
                endpoint: &str,
                client: &Client,
            ) -> Result<lunarlight_http::Request, Error> {
                <$posted>::request(self, endpoint, client)
            }

            fn preview(
                &self,
                endpoint: &str,
                client: &Client,
            ) -> Result<lunarlight_oauth::Preview, Error> {
                <$posted>::preview(self, endpoint, client)
            }
        }
    )+};
}

posted!(
    lunarlight_oauth::Grant,
    lunarlight_oauth::DeviceAuthorization,
    lunarlight_oauth::Revocation
);

/// `posted` to an endpoint that may be plain `http` to any host.
pub(super) fn allowed<P: Posted>(posted: &P) -> P {
    posted.clone().allowing_http()
}

/// `posted` naming `agent` as its `User-Agent`.
pub(super) fn identified<P: Posted>(posted: &P, agent: &str) -> P {
    posted.clone().identified(agent)
}

/// `posted` writing its parameters in `names`' order: those it names
/// first, each where it is named, and the rest after them.
pub(super) fn ordered<P: Posted>(posted: &P, names: Steps<'_>) -> P {
    posted.clone().order(&names.all())
}

/// `posted` reading at most `bytes` of the answer.
///
/// # Errors
///
/// A `ValueError` where `bytes` is below zero.
pub(super) fn within<P: Posted>(posted: &P, bytes: i64) -> Result<P, PhpException> {
    Ok(posted.clone().within(number_of(bytes, "a bound in bytes")?))
}

/// `posted` written in `encoding`.
pub(super) fn encoded<P: Posted>(posted: &P, encoding: Encoding) -> P {
    posted.clone().encoding(encoding.read())
}

/// The request `posted` is at `endpoint`, as `client`.
///
/// # Errors
///
/// The `OAuthError` the crate refuses it with.
pub(super) fn request<P: Posted>(
    posted: &P,
    endpoint: &str,
    client: &super::Client,
) -> Result<Request, PhpException> {
    let written = posted.request(endpoint, &client.0);
    written
        .map(|request| Request(Some(request)))
        .map_err(OAuthError::thrown)
}

/// The preview of the request `posted` is at `endpoint`, as `client`.
///
/// # Errors
///
/// The `OAuthError` the crate refuses it with.
pub(super) fn preview<P: Posted>(
    posted: &P,
    endpoint: &str,
    client: &super::Client,
) -> Result<Preview, PhpException> {
    let written = posted.preview(endpoint, &client.0);
    written.map(Preview).map_err(OAuthError::thrown)
}
