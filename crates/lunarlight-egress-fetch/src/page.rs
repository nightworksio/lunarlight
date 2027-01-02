//! Requests a page sends to the server it came from.

use std::future::Future;

use js_sys::{Reflect, global};
use lunarlight_egress::Timeout;
use lunarlight_http::{
    Http, HttpError, Request, Response, ShownHeaders, Streamed, StreamedHttp, UnansweredKind,
};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;

use crate::fetch::sent;
use crate::limits::unpaged;

/// [`Http`] and [`StreamedHttp`] over the `fetch` of the page this runs in, held to the page's own
/// origin.
///
/// No policy stands before it, as none is left to choose: a page asks the
/// server it came from, whose cookies the browser sends along. A request to
/// another origin is refused before it is sent, and a redirect is not
/// followed, so neither a cookie nor a token of the page's is led elsewhere.
///
/// A browser that says it is offline sends nothing, and the request is
/// [`Unconnected`](UnansweredKind::Unconnected), but where the page came from
/// this machine itself: a program a person runs there is reached without a
/// network, and is asked whatever the browser says. One that was sent and failed
/// is [`Broken`](UnansweredKind::Broken) even where the network is what
/// failed: `fetch` does not say how far it came, so it may have been acted
/// on.
#[derive(Debug, Clone)]
pub struct PageHttp {
    idle: Timeout,
    total: Timeout,
    shown: ShownHeaders,
}

impl PageHttp {
    /// The same client, the headers of an answer that are shown where it is
    /// printed being those of `shown`, rather than the
    /// [standard](ShownHeaders::STANDARD) ones.
    #[must_use]
    pub fn showing(self, shown: ShownHeaders) -> Self {
        Self { shown, ..self }
    }
}

/// A client of the server the page came from, which gives a request up once
/// nothing has come back for `idle`, or after `total` in all.
#[must_use]
pub const fn page(idle: Timeout, total: Timeout) -> PageHttp {
    PageHttp {
        idle,
        total,
        shown: ShownHeaders::STANDARD,
    }
}

/// The origin of the page this runs in, `https://notes.example`: the address
/// its API is below. None where this runs in no page.
#[must_use]
pub fn page_origin() -> Option<String> {
    said("location", "origin")?.as_string()
}

/// What the member `member` of the host's `name` holds, where it has both.
fn said(name: &str, member: &str) -> Option<JsValue> {
    let named = Reflect::get(&global(), &name.into()).ok()?;
    Reflect::get(&named, &member.into()).ok()
}

/// The whole of what is streamed, so that one path sends both.
impl Http for PageHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.stream(request).await?.whole().await
    }
}

impl StreamedHttp for PageHttp {
    /// The future is made and awaited on the page's one thread, as
    /// `FetchHttp`'s is on a Worker's.
    fn stream(&self, request: Request) -> impl Future<Output = Result<Streamed, HttpError>> + Send {
        let Self { idle, total, shown } = self.clone();
        SendWrapper::new(async move {
            // Only a browser that says no is offline: one that says yes may
            // be, and one that says nothing is asked.
            let online = said("navigator", "onLine").and_then(|online| online.as_bool());
            let origin = page_origin();
            if let Some(refused) = unpaged(&request, origin.as_deref(), online == Some(false)) {
                return Err(refused);
            }
            let url = request.url.clone();
            let streamed = sent(request, idle, Some(total), None, &shown).await?;
            // A page is not shown where a redirect leads, nor its status: it
            // is told of one by a status there is none of.
            if streamed.head().status == 0 {
                let why = "it was answered with a redirect, which a page is not shown";
                return Err(HttpError::new(UnansweredKind::Broken, &url, why));
            }
            Ok(streamed)
        })
    }
}
