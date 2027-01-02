//! What an application gains with a single-page app: its routes.

use std::sync::Arc;

use http::{HeaderName, HeaderValue, StatusCode};
use lunarlight_moth::{
    Answer as _, AnswerStream, Answered, Answering, App, Extract, Handler, Hold, Incoming, Piece,
    Refusal, Response, Wiring,
};
use lunarlight_spa::{Answer, Kept, Site};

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
        let security = site.security_headers().iter();
        let security = security.filter_map(|(name, value)| header(name, value));
        let security: Arc<[_]> = security.collect();
        let site = Arc::new(site);
        site.paths().try_fold(self, |app, path| {
            let serving = Serving {
                site: Arc::clone(&site),
                security: Arc::clone(&security),
            };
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
struct Serving {
    site: Arc<Site>,
    /// The site's security headers as `http` holds them, which each answer
    /// shares: a page's policy is the longest of its headers by far.
    security: Arc<[(HeaderName, HeaderValue)]>,
}

/// The header `name` of `value`, where HTTP has one: every one the engine
/// writes.
fn header(name: &str, value: &str) -> Option<(HeaderName, HeaderValue)> {
    let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
    Some((name, HeaderValue::from_str(value).ok()?))
}

/// What [`Serving`] takes: the request whole.
enum Whole {}

impl<C> Handler<C, Whole> for Serving {
    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering {
        let streaming = <Option<AnswerStream> as Extract<C>>::extract(&incoming, context);
        let headers = incoming.received();
        let (method, path) = (incoming.method().as_str(), incoming.uri().path());
        let answer = self.site.answer(method, path, &headers);
        // A path of a template that ends as a file of the app does is a file
        // that is not there.
        Answering::ready(answer.map_or_else(
            || Refusal::NotFound.answer(),
            |found| said(&found, &self.security, streaming.ok().flatten()),
        ))
    }
}

/// `answer` as Moth answers it, through `streaming` where its host sends an
/// answer as it is written.
///
/// Every answer of the app passes here. One of the bytes of a file, a `200`
/// or a `206`, is sent from where the site keeps them where the host
/// streams, and copied for no request: the pipeline packs none of it then,
/// as a file is packed beforehand, by whoever builds the app. Elsewhere it is
/// answered whole, and the pipeline may pack it.
///
/// One whose bytes were packed beforehand says so in its `content-encoding`,
/// so nothing packs it again on its way out. A `304` has no such header, and
/// [`Answer::whole`] says what it stands for. Where that has a coding, or the
/// host streams, its tag stays strong, as the tag of the bytes the client
/// holds is. Where it has none on a host that answers whole, the pipeline may
/// have packed it, and is told of the body, so that the `304` says the tag it
/// gave.
///
/// What `security` holds is shared with the answer, and every other header is
/// written for it.
fn said(
    answer: &Answer<'_>,
    security: &[(HeaderName, HeaderValue)],
    streaming: Option<AnswerStream>,
) -> Answered {
    // The engine answers with statuses and headers HTTP has.
    let status = StatusCode::from_u16(answer.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let headers = answer.headers().filter_map(|(name, value)| {
        let shared = security
            .iter()
            .find(|(named, _)| named.as_str() == name)
            .cloned();
        shared.or_else(|| header(name, value))
    });
    match streaming {
        Some(stream) if matches!(status, StatusCode::OK | StatusCode::PARTIAL_CONTENT) => {
            let piece = match answer.kept() {
                Kept::Lasting(bytes) => Piece::from(bytes),
                Kept::Shared { bytes, range } => Piece::shared(bytes, range),
            };
            let pieces = stream.whole(piece).status(status);
            let pieces = headers.fold(pieces, |pieces, (name, value)| pieces.header(name, value));
            pieces.answer()
        }
        streaming => {
            let mut response = Response::new(answer.body().to_vec());
            *response.status_mut() = status;
            for (name, value) in headers {
                response.headers_mut().insert(name, value);
            }
            match answer.whole() {
                Some(whole) if whole.coding.is_none() && streaming.is_none() => {
                    response.answer().standing_for(whole.length, whole.media)
                }
                _ => response.answer(),
            }
        }
    }
}

#[cfg(test)]
mod tests;
