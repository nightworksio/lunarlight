//! What every provider's request is written with: the request itself, the
//! key in its header, an image's bytes, and the parts read back.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::{Method, Request};
use lunarlight_secret::SecretText;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::api::Api;
use crate::ask::Image;
use crate::error::{Error, Kind};

/// How a provider takes its key where the caller names no header.
pub(crate) enum KeyIn {
    /// `Authorization: Bearer <key>`.
    Bearer,
    /// The key alone, in the header of this name.
    Header(&'static str),
}

/// The `POST` of `body` to `path` below the API's base, asking for JSON
/// and reading at most the answer its limits allow, with the key as the
/// caller named its header or else as `key_in` says, after `headers`.
pub(crate) fn post(
    api: &Api,
    path: &str,
    body: &Value,
    headers: &[(&str, &str)],
    key_in: KeyIn,
) -> Request {
    let url = SecretText::plain(format!("{}{path}", api.base()));
    let mut request = Request::new(Method::Post, url)
        .json(body.to_string())
        .at_most(api.read_within().most_answer());
    for (name, value) in headers {
        request = request.header(*name, SecretText::plain(*value));
    }
    let Some(key) = api.secret() else {
        return request;
    };
    match (api.header(), key_in) {
        (None, KeyIn::Bearer) => request.bearer(key.clone()),
        (Some(name), _) | (None, KeyIn::Header(name)) => {
            request.header(name, SecretText::secret(key.clone()))
        }
    }
}

/// An image's bytes in base64, as every provider takes them in JSON.
pub(crate) fn base64(image: &Image) -> String {
    STANDARD.encode(image.bytes())
}

/// An image as a `data:` URL, as `OpenAI`'s APIs take one.
pub(crate) fn data_url(image: &Image) -> String {
    format!(
        "data:{};base64,{}",
        image.kind().media_type(),
        base64(image)
    )
}

/// `envelope` read as the shape `T` a provider writes, each struct from an
/// object alone: serde would read one from an array as well, item by item.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not.
pub(crate) fn shape<T: DeserializeOwned>(envelope: Value) -> Result<T, Error> {
    lunarlight_json::strict::from_value(envelope).map_err(|_| Error::new(Kind::Malformed))
}

/// The sum of the counts, which no provider's count reaches the end of.
pub(crate) fn total(counts: &[Option<u64>]) -> u64 {
    counts
        .iter()
        .flatten()
        .fold(0_u64, |sum, count| sum.saturating_add(*count))
}
