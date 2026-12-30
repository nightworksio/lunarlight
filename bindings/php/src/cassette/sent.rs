//! A request and a response between PHP's classes and the bridge's JSON.

use ext_php_rs::exception::PhpException;
use lunarlight_bridge::Failure;
use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_http::{Headers, Request, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bridged;
use crate::failure;
use crate::http::{HttpError, Kind as _, UnansweredKind};
use crate::lent::Lent;

/// A body as the bridge writes one: its text, or its bytes in base64 where
/// they are no UTF-8, or neither where it was not kept.
#[derive(Default, Clone, Deserialize)]
pub(super) struct Form {
    text: Option<String>,
    base64: Option<String>,
}

impl Form {
    /// Its bytes, or nothing where it was not kept.
    pub(super) fn bytes(&self) -> Option<Vec<u8>> {
        let encoded = || self.base64.as_deref().and_then(decode_base64);
        let text = self.text.as_ref().map(|text| text.clone().into_bytes());
        text.or_else(encoded)
    }
}

/// `bytes` as the bridge reads a body.
fn form(bytes: &[u8]) -> Value {
    std::str::from_utf8(bytes).map_or_else(
        |_| json!({ "base64": encode_base64(bytes) }),
        |text| json!({ "text": text }),
    )
}

/// `request` as the bridge reads one, and the secrets it names.
///
/// # Errors
///
/// The `HttpError` of a request no client sends, as every client refuses
/// it: a header that cannot be written, and a bound secret its URL would
/// take elsewhere, one its body was written from included, which the bridge
/// is not told of.
pub(super) fn sent(request: &Request) -> Result<(String, Lent<'static>), PhpException> {
    if let Some(refused) = request.unsendable() {
        return Err(HttpError::thrown(refused));
    }
    let mut lent = Lent::default();
    let url = lent.pieces(&request.url);
    let headers = request.headers.iter();
    let headers = headers.map(|(name, value)| json!([name, lent.pieces(value)]));
    let headers: Vec<Value> = headers.collect();
    let sent = json!({
        "method": request.method.as_str(),
        "url": url,
        "headers": headers,
        "body": form(&request.body),
        "sealed": request.sealed,
    });
    Ok((sent.to_string(), lent))
}

/// What the application's client answered, as the bridge reads one.
pub(super) fn answer(response: &Response) -> Value {
    let headers = response.headers.iter();
    let headers = headers.map(|(name, value)| json!([name, value.expose().as_str()]));
    json!({
        "status": response.status,
        "headers": headers.collect::<Vec<_>>(),
        "body": response.body.as_deref().map(form),
    })
}

/// A response, as the bridge answers one.
#[derive(Deserialize)]
struct Replied {
    status: u16,
    headers: Vec<(String, String)>,
    body: Option<Form>,
}

/// The response the bridge `answered` to `request`, read within as much of
/// its body as the request asked to read.
///
/// # Errors
///
/// An `Error` where the answer cannot be read, which the bridge never
/// answers.
pub(super) fn replied(answered: &str, request: &Request) -> Result<Response, PhpException> {
    let replied: Replied = bridged::typed(answered)?;
    let response = Response {
        status: replied.status,
        headers: Headers::received(replied.headers),
        body: replied.body.and_then(|body| body.bytes()),
        most: usize::MAX,
    };
    Ok(response.within(request.reads()))
}

/// The `HttpError` of `request`, which went unanswered as `failure` says,
/// for the reason it gives.
///
/// The engine's sentence is made of how the request went, its URL without
/// its credentials and the reason, which stands last, so the reason is what
/// follows the same sentence made with none.
pub(super) fn unanswered(failure: &Failure, request: &Request) -> PhpException {
    let thrown = UnansweredKind::of(failure.kind).map(|kind| {
        let error =
            |reason: &str| lunarlight_http::HttpError::new(kind.read(), &request.url, reason);
        let before = error("").to_string();
        let reason = failure.message.strip_prefix(&before);
        HttpError::thrown(error(reason.unwrap_or(&failure.message)))
    });
    thrown
        .ok_or(("the request cannot be answered", failure))
        .unwrap_or_else(failure::unmet)
}
