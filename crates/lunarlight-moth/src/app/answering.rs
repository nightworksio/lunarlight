//! How an application answers a request: what its guards make of it, the
//! route that is found for it, and what is told of its answer.

use std::future::Future;
use std::sync::Arc;

use http::request::Parts;
use http::{Request, StatusCode};
use lunarlight_http::PathTemplate;

use super::App;
use crate::answer::{Answer, Answered, Response, empty};
#[cfg(feature = "limit")]
use crate::carried::Carried;
use crate::held::Hold;
use crate::incoming::Incoming;
#[cfg(feature = "limit")]
use crate::limit::Asked;
use crate::log::Logger;
#[cfg(feature = "limit")]
use crate::panics::caught_at_once;
use crate::panics::{Panic, Panicked, caught};
use crate::pipeline::Said;
use crate::refusal::Refusal;
use crate::router::Found;
use crate::stream::read::{Arriving, BodyStream, Slot};
use crate::unread::Unread;
use crate::watch::{self, Ended};

/// What lets a request into a connection its host holds, once the
/// admissions put who sent it beside it, as [`App::answer_admitting`] asks.
pub(super) type Admits<'a> = &'a (dyn Fn(&Parts) -> Result<(), Refusal> + Sync);

/// A request's body, as its host hands it over.
pub(super) enum Arrived {
    /// Read whole.
    Whole(Vec<u8>),
    /// To be read as it is asked for.
    Pieces(Arriving),
}

impl Arrived {
    /// How many bytes of it are there.
    fn length(&self) -> usize {
        match self {
            Self::Whole(body) => body.len(),
            Self::Pieces(_) => 0,
        }
    }
}

/// The refusal of the request that `panic` broke, once what it said is
/// written through `logger`, the request's.
pub(super) fn panicked(panic: &Panic, logger: &Logger) -> Refusal {
    logger.error(&panic.line());
    Refusal::from(Panicked)
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The answer to `request`, its body or why it was not read, as
    /// [`App::answer`] and [`App::answer_unread`] say, asking `admits`,
    /// where there is one, once the admissions ran.
    ///
    /// The application's code is caught where it panics as it is called,
    /// further in, so that its request is refused as any other is. What is
    /// caught here is a panic of what follows a request or writes its line,
    /// a watch or a sink: its answer is a bare `500`, as whatever would say
    /// more is what broke.
    pub(super) fn answering<'a>(
        &'a self,
        request: Request<Result<Arrived, Unread>>,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Response> + Send + 'a {
        // The work starts within what catches it, its first steps too.
        let work = async move { self.guarded(request, admits).await };
        async move {
            let answer = caught(work).await;
            answer.unwrap_or_else(|_| empty(StatusCode::INTERNAL_SERVER_ERROR))
        }
    }

    /// The answer to `request`, as [`App::answering`] says, once its guards
    /// held it.
    fn guarded<'a>(
        &'a self,
        request: Request<Result<Arrived, Unread>>,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Response> + Send + 'a {
        let (mut parts, body) = request.into_parts();
        let pipeline = &self.pipeline;
        let began = pipeline.logs.now();
        let id = pipeline.id(&parts.headers);
        let carried = self.carrying(&mut parts);
        let watching = pipeline.watching(&mut parts, id.as_ref());
        let logger = pipeline.logger(id.as_ref(), watch::trace(&watching));
        let method = parts.method.clone();
        let path = parts.uri.path().to_owned();
        let mut crossing = self.guards.crossing(&parts);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let length = body.as_ref().map(Arrived::length).map_err(|unread| *unread);
        let stopped = self.stopped(&parts, length, preflight);
        #[cfg(feature = "limit")]
        let asked = caught_at_once(|| self.guards.asked(&parts));
        async move {
            let (answered, route) = if let Some(answered) = stopped {
                (answered, None)
            } else {
                #[cfg(feature = "limit")]
                let limited = self.limited(asked, &logger, &carried).await;
                #[cfg(not(feature = "limit"))]
                let limited: Option<Refusal> = None;
                if let Some(refusal) = limited {
                    (refusal.answer(), None)
                } else {
                    // A body that was not read stopped the request above.
                    let body = body.unwrap_or(Arrived::Whole(Vec::new()));
                    self.begin(parts, body, logger.clone(), admits)
                        .await
                        .unwrap_or_else(|refusal| (refusal.answer(), None))
                }
            };
            let said = Said {
                method: &method,
                path: &path,
                route: route.as_deref().map(PathTemplate::as_str),
                logger: &logger,
                began,
            };
            let response = pipeline.finish(answered, &said);
            let response = Self::sent(response, &method, crossing, &carried);
            let ended = Ended::Answered {
                status: response.status(),
                route: route.as_deref(),
            };
            watch::ended(watching, &ended);
            response
        }
    }

    /// The refusal of the request that `asked` says is each subject to the
    /// rate limits, or that a panic of a limit's was found instead: of a
    /// limit past which it is, and of a panic, as a limit that broke holds
    /// nobody. What is left of the limits is held in `carried`.
    #[cfg(feature = "limit")]
    pub(super) async fn limited(
        &self,
        asked: Result<Asked, Panic>,
        logger: &Logger,
        carried: &Carried,
    ) -> Option<Refusal> {
        let held = match asked {
            Ok(asked) => caught(self.guards.limit(&asked, logger, carried)).await,
            Err(panic) => Err(panic),
        };
        match held {
            Ok(held) => held.err(),
            Err(panic) => Some(panicked(&panic, logger)),
        }
    }

    /// The answer to the request of `request` with a body of `length`
    /// bytes, or of one that was not read, that its guards give before any
    /// route or rate limit is asked, where they give one: its refusal where
    /// it was sent elsewhere, its body is past the limit or was not read,
    /// and else the answer to its `preflight`, where it is a browser's.
    ///
    /// A body that was not read is refused before the rate limits, as one
    /// past the limit is. A limit keeps a client from a handler, and no
    /// handler sees such a request, so none is got past; counting it would
    /// give whoever breaks off its bodies a write to the limits' store for
    /// each, and let a request that did nothing take from the bucket of
    /// whoever it names.
    pub(super) fn stopped(
        &self,
        request: &http::request::Parts,
        length: Result<usize, Unread>,
        preflight: Option<Result<http::HeaderMap, crate::CorsRefused>>,
    ) -> Option<Answered> {
        if let Err(refusal) = self.guards.here(request) {
            return Some(refusal.answer());
        }
        let read = length.unwrap_or_default();
        let headers = &request.headers;
        let over = if self.reads_pieces(request) {
            self.pipeline.outsized(headers)
        } else {
            self.pipeline.oversized(headers, read)
        };
        if let Some(refusal) = over {
            return Some(refusal.answer());
        }
        if let Err(unread) = length {
            return Some(Refusal::from(unread).answer());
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

    /// The handler's answer to the request of `parts` and `body`, which logs
    /// through `logger`, once each admission that is read of it put beside it
    /// what it found, each [`App::before`] let it past and `admits`, where
    /// there is one, let it in, and its route's template, or none where the
    /// handler is [`App::fallback`]'s; the answer of a `before` in the
    /// handler's place; or the refusal of a path nothing answers, of `admits`,
    /// or of a request any of them panicked at, whose route is known all the
    /// same.
    async fn begin(
        &self,
        mut parts: Parts,
        arrived: Arrived,
        logger: Logger,
        admits: Option<Admits<'_>>,
    ) -> Result<(Answered, Option<Arc<PathTemplate>>), Refusal> {
        let limits = self.pipeline.limits;
        let body = match (arrived, self.reads_pieces(&parts)) {
            (Arrived::Whole(body), false) => body,
            // Nobody read a body its handler takes whole.
            (Arrived::Pieces(_), false) => return Err(Refusal::Broken),
            (arrived, true) => {
                let arriving = match arrived {
                    Arrived::Whole(body) => Arriving::whole(body),
                    Arrived::Pieces(arriving) => arriving,
                };
                let most = limits.most_read().most();
                let stream = BodyStream::new(arriving, &parts.headers, most);
                parts.extensions.insert(Slot::of(stream));
                Vec::new()
            }
        };
        let (answers, template) = match self.router.find(&parts.method, parts.uri.path(), &mut 0) {
            Found::Route(route) => (&route.handler, Some(Arc::clone(&route.template))),
            Found::Unrouted => (self.fallback.as_ref().ok_or(Refusal::NotFound)?, None),
            Found::Unallowed(allowed) => return Err(Refusal::MethodNotAllowed { allowed }),
        };
        let values = template
            .as_deref()
            .and_then(|template| template.matches(parts.uri.path()))
            .unwrap_or_default()
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        let work = async {
            let connecting = admits.map_or(&[][..], |_| &self.connecting);
            let asks = [answers.asks.as_slice(), connecting];
            self.admissions.admit(&asks, &mut parts).await;
            if let Err(answered) = self.middleware.before(&mut parts).await {
                return Ok(answered);
            }
            if let Some(admits) = admits {
                admits(&parts)?;
            }
            let logger = logger.clone();
            let incoming = Incoming::new(parts, body, template.clone(), values, logger, limits);
            Ok::<Answered, Refusal>((answers.handler)(incoming, &self.context).await)
        };
        let answered = match caught(work).await {
            Ok(answered) => answered?,
            Err(panic) => panicked(&panic, &logger).answer(),
        };
        Ok((answered, template))
    }
}
