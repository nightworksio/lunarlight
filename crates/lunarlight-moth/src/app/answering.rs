//! How an application answers a request: what its guards make of it, the
//! route that is found for it, and what is told of its answer.

use std::future::Future;
use std::sync::Arc;

use http::request::Parts;
use http::{Request, StatusCode};
use lunarlight_http::PathTemplate;

use super::App;
use crate::answer::{Answer, Answered, Response, empty};
use crate::held::Hold;
use crate::ids::RequestId;
use crate::incoming::Incoming;
use crate::log::Logger;
use crate::pipeline::Said;
use crate::refusal::Refusal;
use crate::router::Found;
use crate::watch::{self, Ended};

/// What lets a request into a connection its host holds, once the
/// admissions put who sent it beside it, as [`App::answer_admitting`] asks.
type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The answer to `request`, as [`App::answer`] says, asking `admits`,
    /// where there is one, once the admissions ran.
    pub(super) fn answering<'a, B: Into<Vec<u8>>>(
        &'a self,
        request: Request<B>,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Response> + Send + 'a {
        let (mut parts, body) = request.into_parts();
        let body: Vec<u8> = body.into();
        let pipeline = &self.pipeline;
        let id = pipeline.id(&parts.headers);
        let watching = pipeline.watching(&mut parts, id.as_ref());
        let method = parts.method.clone();
        let path = parts.uri.path().to_owned();
        let mut crossing = self.guards.crossing(&parts);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let stopped = self.stopped(&parts, body.len(), preflight);
        #[cfg(feature = "limit")]
        let asked = self.guards.asked(&parts);
        async move {
            let (answered, route) = if let Some(answered) = stopped {
                (answered, None)
            } else {
                #[cfg(feature = "limit")]
                let limited = self
                    .guards
                    .limit(&asked, &pipeline.logs, id.as_ref())
                    .await
                    .err();
                #[cfg(not(feature = "limit"))]
                let limited: Option<Refusal> = None;
                match limited {
                    Some(refusal) => (refusal.answer(), None),
                    None => match self.begin(parts, body, id.clone(), admits).await {
                        Ok((answered, template)) => (answered, Some(template)),
                        Err(refusal) => (refusal.answer(), None),
                    },
                }
            };
            let routed = match &route {
                Some(template) => template.as_str().to_owned(),
                None => path,
            };
            let said = Said {
                method: &method,
                routed: &routed,
                id: id.as_ref(),
            };
            let mut response = pipeline.finish(answered, &said);
            if let Some(crossing) = crossing {
                crossing.carry(response.headers_mut());
            }
            let ended = Ended::Answered {
                status: response.status(),
                route: route.as_deref(),
            };
            watch::ended(watching, &ended);
            response
        }
    }

    /// The answer to the request of `request` with a body of `length`
    /// bytes that its guards give before any route or rate limit is asked,
    /// where they give one: its refusal where it was sent elsewhere or its
    /// body is past the limit, and else the answer to its `preflight`,
    /// where it is a browser's.
    pub(super) fn stopped(
        &self,
        request: &http::request::Parts,
        length: usize,
        preflight: Option<Result<http::HeaderMap, crate::CorsRefused>>,
    ) -> Option<Answered> {
        if let Err(refusal) = self.guards.here(request) {
            return Some(refusal.answer());
        }
        if let Some(refusal) = self.pipeline.oversized(&request.headers, length) {
            return Some(refusal.answer());
        }
        match preflight? {
            Ok(allowed) => {
                let mut answer = empty(StatusCode::NO_CONTENT);
                *answer.headers_mut() = allowed;
                Some(answer.answer())
            }
            Err(refused) => Some(Refusal::Preflight { refused }.answer()),
        }
    }

    /// The handler's answer to the request of `parts` and `body` with the
    /// id `id`, once each admission put beside it what it found, each
    /// [`App::before`] let it past and `admits`, where there is one, let
    /// it in, and its route's template; the answer of a `before` in the
    /// handler's place; or the refusal of a path no route answers, or of
    /// `admits`.
    async fn begin(
        &self,
        mut parts: Parts,
        body: Vec<u8>,
        id: Option<RequestId>,
        admits: Option<Admits<'_>>,
    ) -> Result<(Answered, Arc<PathTemplate>), Refusal> {
        let route = match self.router.find(&parts.method, parts.uri.path(), &mut 0) {
            Found::Route(route) => route,
            Found::Unrouted => return Err(Refusal::NotFound),
            Found::Unallowed(allowed) => return Err(Refusal::MethodNotAllowed { allowed }),
        };
        let values = route
            .template
            .matches(parts.uri.path())
            .unwrap_or_default()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let template = Arc::clone(&route.template);
        self.admissions.admit(&mut parts).await;
        if let Err(answered) = self.middleware.before(&mut parts).await {
            return Ok((answered, template));
        }
        if let Some(admits) = admits {
            admits(&parts)?;
        }
        let logger = Logger::new(Arc::clone(&self.pipeline.logs), id);
        let limits = self.pipeline.limits;
        let incoming = Incoming::new(parts, body, Arc::clone(&template), values, logger, limits);
        Ok(((route.handler)(incoming, &self.context).await, template))
    }
}
