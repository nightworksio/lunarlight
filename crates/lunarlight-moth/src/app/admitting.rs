//! How a request its host hands to something other than a route is let in: a
//! connection the host holds by means of its own.

use std::future::Future;

use http::StatusCode;
use http::request::Parts;

use super::{App, answering};
use crate::answer::{Answer, Response};
use crate::carried::Carried;
use crate::held::Hold;
use crate::ids::RequestId;
#[cfg(feature = "limit")]
use crate::panics::caught_at_once;
use crate::panics::{Panic, caught};
use crate::pipeline::Said;
use crate::reader::Reading;
use crate::refusal::Refusal;

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// What the guards the application declared make of `request`, which
    /// its host hands to something other than a route: a connection it
    /// holds by means of its own, which the application opens for it.
    ///
    /// It is held as [`App::answer`] holds every request, before any route
    /// would see it: one sent elsewhere or from a page of another site is
    /// refused, a browser's preflight is answered, and the rate limits are
    /// asked, so that a connection opened past the router is guarded as
    /// any request is, what [`App::admitting_first`] takes among it. Where it
    /// passes, each admission that
    /// [`App::connecting`] names, or middleware of the application's reads,
    /// puts beside it what it found, as [`App::admitting`] says, each
    /// [`App::before`] is asked of it, and may answer it, and its id is
    /// put beside it too, for [`App::refuse`]: so whatever holds
    /// the connection reads who opened it from its extensions, as a
    /// handler's extractors do. The answer is then the headers that
    /// whatever answers it carries, its id, its security headers and what
    /// its CORS says of it;
    /// where it does not pass, the response that answers it in its place,
    /// its line written to the log.
    ///
    /// # Errors
    ///
    /// The response a guard or an [`App::before`] answers the request
    /// with in place of whatever the host would hand it to.
    pub fn admit<'a>(
        &'a self,
        request: &'a mut Parts,
    ) -> impl Future<Output = Result<http::HeaderMap, Response>> + Send + 'a {
        let pipeline = &self.pipeline;
        let began = pipeline.logs.now();
        let id = pipeline.id(&request.headers);
        let carried = self.carrying(request);
        let reader = pipeline.reader(request);
        let logger = pipeline.logger(id.as_ref(), None);
        let method = request.method.clone();
        let path = request.uri.path().to_owned();
        let mut crossing = self.guards.crossing(request);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let pieces = self.routed(&request.method, &request.uri).pieces;
        let stopped = self.stopped(request, Ok(0), pieces, preflight);
        #[cfg(feature = "limit")]
        let asked = caught_at_once(|| self.guards.asked(request));
        async move {
            #[cfg(feature = "limit")]
            let stopped = match stopped {
                Some(answered) => Some(answered),
                None => self
                    .limited(asked, &logger, &carried)
                    .await
                    .map(Answer::answer),
            };
            let stopped = if stopped.is_some() {
                stopped
            } else {
                let passing = async {
                    let asked = match self.admitted_first(request, 0, pieces, &logger).await {
                        Ok(asked) => asked,
                        Err(answered) => return Some(answered),
                    };
                    self.admissions
                        .admit(&[self.connecting.as_slice()], asked, request)
                        .await;
                    self.middleware.before(request).await.err()
                };
                let refused = |panic: Panic| answering::panicked(&panic, &logger).answer();
                caught(passing)
                    .await
                    .unwrap_or_else(|panic| Some(refused(panic)))
            };
            if let Some(answered) = stopped {
                let said = Said {
                    method: &method,
                    path: &path,
                    route: None,
                    logger: &logger,
                    began,
                    reader,
                    head: Some(&*request),
                };
                let response = pipeline.finish(answered, &said);
                return Err(Self::sent(response, &method, crossing, &carried));
            }
            let mut headers = http::HeaderMap::new();
            pipeline.identify(&mut headers, id.as_ref());
            if let Some(crossing) = crossing {
                crossing.carry(&mut headers);
            }
            // Whatever answers it, it is sent nowhere else.
            carried.write(StatusCode::OK, &mut headers);
            if let Some(id) = id {
                request.extensions.insert(id);
            }
            Ok(headers)
        }
    }

    /// The answer to the request of `request`, which [`App::admit`] let
    /// past, refused by whatever its host handed it to, as a connection's
    /// own check refuses one whose bearer token does not hold.
    ///
    /// It is answered as [`App::answer`] answers a refusal: as a problem
    /// document, with the request's id that [`App::admit`] put beside it
    /// and what its CORS says of it, and with its line in the log.
    #[must_use]
    pub fn refuse(&self, request: &Parts, refusal: Refusal) -> Response {
        let id = request.extensions.get::<RequestId>();
        let said = Said {
            method: &request.method,
            path: request.uri.path(),
            route: None,
            logger: &self.pipeline.logger(id, None),
            began: None,
            reader: Reading::of(request),
            head: Some(request),
        };
        let response = self.pipeline.finish(refusal.answer(), &said);
        let own = || self.carried(None);
        let carried = Carried::of(request).cloned().unwrap_or_else(own);
        let crossing = self.guards.crossing(request);
        Self::sent(response, &request.method, crossing, &carried)
    }
}
