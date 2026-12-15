//! Requests sent with `fetch`.

use std::future::Future;

use js_sys::{Array, Error, Object, Reflect, Uint8Array};
use lunarlight_egress::{Egress, NoResolver, Policy, Timeout, Unkept, timer_millis};
use lunarlight_http::{Capped, Headers, Http, HttpError, Request, Response, UnansweredKind};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use crate::limits::{unsendable, without_url};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = AbortSignal)]
    type Limit;

    #[wasm_bindgen(static_method_of = Limit, js_class = "AbortSignal")]
    fn timeout(milliseconds: i32) -> Limit;

    #[wasm_bindgen(method, getter)]
    fn aborted(this: &Limit) -> bool;

    #[wasm_bindgen(js_name = Request)]
    type Asked;

    #[wasm_bindgen(constructor, js_class = "Request", catch)]
    fn new(url: &str, with: &JsValue) -> Result<Asked, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn url(this: &Asked) -> String;

    #[wasm_bindgen(js_name = Response)]
    type Answered;

    #[wasm_bindgen(catch)]
    async fn fetch(asked: &Asked) -> Result<Answered, JsValue>;

    #[wasm_bindgen(method, getter)]
    fn status(this: &Answered) -> u16;

    #[wasm_bindgen(method, getter)]
    fn headers(this: &Answered) -> JsValue;

    #[wasm_bindgen(method, getter)]
    fn body(this: &Answered) -> Option<Stream>;

    #[wasm_bindgen(js_name = ReadableStream)]
    type Stream;

    #[wasm_bindgen(method, js_name = getReader)]
    fn reader(this: &Stream) -> Reader;

    #[wasm_bindgen(js_name = ReadableStreamDefaultReader)]
    type Reader;

    #[wasm_bindgen(method, catch)]
    async fn read(this: &Reader) -> Result<Part, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn cancel(this: &Reader) -> Result<JsValue, JsValue>;

    type Part;

    #[wasm_bindgen(method, getter)]
    fn value(this: &Part) -> Option<Uint8Array>;
}

/// [`Http`] over the `fetch` of the Worker this runs in.
///
/// It is made by [`client`] alone, behind the policy: `fetch` goes wherever a
/// URL leads, and there is nothing on a request it could be held to.
#[derive(Debug, Clone)]
pub struct FetchHttp {
    total: Timeout,
}

/// A client that sends what `policy` allows, as far as `fetch` can keep it.
///
/// `Policy::STANDARD.outward(Outward::NamesUnchecked)` is the one for URLs
/// that anybody else may choose. A name that leads inward is not caught under it.
///
/// # Errors
///
/// When the policy asks what `fetch` cannot keep, as [`Unkept`] says. The
/// standard policy does, because it has names checked.
pub fn client(policy: Policy) -> Result<Egress<FetchHttp, NoResolver>, Unkept> {
    let http = FetchHttp {
        total: policy.total,
    };
    Egress::hosted(http, policy)
}

impl Http for FetchHttp {
    /// The future is made and awaited on one thread, which in a Worker is the
    /// only one there is. That makes it `Send`, as the port asks, although the
    /// JavaScript values in it are not.
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        let total = timer_millis(self.total);
        SendWrapper::new(async move {
            if let Some(refused) = unsendable(&request) {
                return Err(refused);
            }
            exchange(&request, total)
                .await
                .map_err(|(unanswered, why)| HttpError::new(unanswered, &request.url, why))
        })
    }
}

/// What `request`, which may be sent, is answered with, within `total`
/// milliseconds.
async fn exchange(request: &Request, total: i32) -> Result<Response, (UnansweredKind, String)> {
    let limit = Limit::timeout(total);
    // What the host says of a request it does not take quotes the header it
    // stumbled on, which may hold a credential.
    let asked = asked(request, &limit).map_err(|_| {
        let why = "its URL or one of its headers cannot be sent";
        (UnansweredKind::Refused, why.to_owned())
    })?;
    answered(&asked, request).await.map_err(|thrown| {
        let said = thrown
            .dyn_ref::<Error>()
            .map(|error| String::from(error.message()));
        let said = without_url(&said.unwrap_or_default(), &asked.url());
        // `fetch` does not say whether it connected, so a request it failed on
        // may have been acted on.
        let unanswered = if limit.aborted() {
            UnansweredKind::TimedOut
        } else {
            UnansweredKind::Broken
        };
        (unanswered, said)
    })
}

/// `request` as `fetch` takes one. A redirect is the answer: whether it is
/// followed is for what checks the next host.
fn asked(request: &Request, limit: &Limit) -> Result<Asked, JsValue> {
    let headers: Array = request
        .headers
        .iter()
        .map(|(name, value)| Array::of2(&name.into(), &value.expose().as_str().into()))
        .collect();
    let body = match request.body.as_slice() {
        [] => JsValue::UNDEFINED,
        body => Uint8Array::from(body).into(),
    };
    let with = Object::new();
    for (name, value) in [
        ("method", request.method.as_str().into()),
        ("headers", headers.into()),
        ("body", body),
        ("redirect", "manual".into()),
        ("signal", limit.into()),
    ] {
        Reflect::set(&with, &name.into(), &value)?;
    }
    Asked::new(&request.url.expose(), &with)
}

/// What the host answers `asked` with, its body absent where it is longer
/// than `request` reads. The answer to a `HEAD` has no body to read, and
/// `fetch` gives it none.
async fn answered(asked: &Asked, request: &Request) -> Result<Response, JsValue> {
    let answered = fetch(asked).await?;
    let headers = Array::from(&answered.headers());
    let mut response = Response::new(
        answered.status(),
        Headers::received(headers.iter().filter_map(|pair| {
            let pair = Array::from(&pair);
            Some((pair.get(0).as_string()?, pair.get(1).as_string()?))
        })),
        Vec::new(),
    )
    .within(request.reads());
    if let Some(body) = answered.body()
        && request.method.answered_with_body()
    {
        let announced = response.announced_length();
        response.body = read(&body.reader(), request.reads(), announced).await?;
    }
    Ok(response)
}

/// The body `reader` reads, or nothing where it is longer than `most`: not
/// read at all where `announced` says so, and otherwise measured before it is
/// copied, and given up as soon as it is too long. A length announced with a
/// coding is none, as `fetch` hands over the body it decoded.
async fn read(
    reader: &Reader,
    most: usize,
    announced: Option<u64>,
) -> Result<Option<Vec<u8>>, JsValue> {
    let mut body = Capped::new(most);
    if body.announced(announced).is_err() {
        // What comes of the body is no part of the answer, so neither is how
        // giving it up went.
        let _ = reader.cancel().await;
        return Ok(None);
    }
    while let Some(part) = reader.read().await?.value() {
        let length = part.length() as usize;
        if body.push_with(length, || part.to_vec()).is_err() {
            // Nothing more is wanted of it, so how the giving up went is not
            // either.
            let _ = reader.cancel().await;
            return Ok(None);
        }
    }
    Ok(body.finish())
}
