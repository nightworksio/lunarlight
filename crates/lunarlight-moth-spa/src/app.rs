//! What an application gains with a single-page app: its routes.

use std::sync::Arc;

use http::{HeaderName, HeaderValue, StatusCode};
use lunarlight_http::Headers;
use lunarlight_moth::{
    Answer as _, Answered, Answering, App, Handler, Hold, Incoming, Refusal, Response, Wiring,
};
use lunarlight_spa::{Answer, Site};

use crate::error::SpaError;

/// What an application gains with a built single-page app.
pub trait AppSpa: Sized {
    /// The application, serving `site`: each of its files, and its page at
    /// each path of the app's own, a route of the application's table.
    ///
    /// It is added outside any group, or in one with no prefix, whose guards
    /// and limits it is then held to: the paths of an app are whole, as the
    /// build wrote them into the page.
    ///
    /// # Errors
    ///
    /// [`SpaError::Route`] where a route of the application's is written as
    /// a path of the app is, and [`SpaError::Prefixed`] inside a group with
    /// a prefix.
    fn spa(self, site: Site) -> Result<Self, SpaError>;
}

impl<C: Send + Sync + 'static, K: Hold> AppSpa for App<C, K> {
    fn spa(self, site: Site) -> Result<Self, SpaError> {
        let site = Arc::new(site);
        site.paths().try_fold(self, |app, path| {
            let serving = Serving(Arc::clone(&site));
            let app = app.get::<Serving, Whole>(path, serving)?;
            let added = app.routes().last();
            if added.is_some_and(|(_, template)| template.as_str() == path) {
                return Ok(app);
            }
            Err(SpaError::Prefixed {
                path: path.to_owned(),
            })
        })
    }
}

/// The handler of every route of an app: the engine answers each by the path
/// the request wrote.
struct Serving(Arc<Site>);

/// What [`Serving`] takes: the request whole.
enum Whole {}

impl<C> Handler<C, Whole> for Serving {
    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn call(&self, incoming: Incoming, _: &Arc<C>) -> Answering {
        let headers = Headers::from(incoming.headers());
        let (method, path) = (incoming.method().as_str(), incoming.uri().path());
        let answer = self.0.answer(method, path, &headers);
        // A path of a template that ends as a file of the app does is a file
        // that is not there.
        Answering::ready(answer.map_or_else(|| Refusal::NotFound.answer(), |found| said(&found)))
    }
}

/// `answer` as Moth answers it.
///
/// Every answer of the app passes here. One whose bytes were packed
/// beforehand says so in its `content-encoding`, so nothing packs it again on
/// its way out. A `304` has no such header, and [`Answer::whole`] says what it
/// stands for. Where that has a coding, its tag stays strong, as the tag of the
/// bytes the client holds is. Where it has none, the pipeline may have packed
/// it, and is told of the body, so that the `304` says the tag it gave.
fn said(answer: &Answer<'_>) -> Answered {
    let mut response = Response::new(answer.body().to_vec());
    // The engine answers with statuses and headers HTTP has.
    *response.status_mut() =
        StatusCode::from_u16(answer.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    for (name, value) in answer.headers() {
        if let Ok(value) = HeaderValue::from_str(value) {
            let name = HeaderName::from_static(name);
            response.headers_mut().insert(name, value);
        }
    }
    match answer.whole() {
        Some(whole) if whole.coding.is_none() => {
            response.answer().standing_for(whole.length, whole.media)
        }
        _ => response.answer(),
    }
}

#[cfg(test)]
mod tests;
