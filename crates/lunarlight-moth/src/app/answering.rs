//! How an application answers a request: what its guards make of it, the
//! route that is found for it, and what is told of its answer.

use std::any::TypeId;
use std::future::Future;
use std::sync::Arc;

use http::request::Parts;
use http::{Request, StatusCode};
use lunarlight_http::PathTemplate;

use super::App;
use super::routed::Routed;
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
use crate::stream::write::Streamed;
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

/// Has `seen`, where it is kept, be the request of `parts` as it stands, its
/// body aside, which is its handler's alone.
fn see(seen: &mut Option<Parts>, parts: &Parts) {
    if let Some(seen) = seen {
        seen.clone_from(parts);
        seen.extensions.remove::<Slot>();
    }
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The answer to `request`, its body or why it was not read, as
    /// [`App::answer`] and [`App::answer_unread`] say, asking `admits`,
    /// where there is one, once the admissions ran.
    ///
    /// The application's code is caught where it panics as it is called,
    /// further in, so that its request is refused as any other is. What is
    /// caught here is a panic of what follows a request or writes its line,
    /// a watch, a sink, what finds a reader or the form of a problem: its
    /// answer is a bare `500`, as whatever would say
    /// more is what broke. `routed` is what its method and its path lead to.
    pub(super) fn answering<'a>(
        &'a self,
        request: Request<Result<Arrived, Unread>>,
        admits: Option<Admits<'a>>,
        routed: Routed<'a, C>,
    ) -> impl Future<Output = Response> + Send + 'a {
        // The work starts within what catches it, its first steps too.
        let work = async move { self.guarded(request, admits, routed).await };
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
        routed: Routed<'a, C>,
    ) -> impl Future<Output = Response> + Send + 'a {
        let (mut parts, body) = request.into_parts();
        let pipeline = &self.pipeline;
        let began = pipeline.logs.now();
        let id = pipeline.id(&parts.headers);
        let carried = self.carrying(&mut parts);
        let reader = pipeline.reader(&mut parts);
        let watching = pipeline.watching(&mut parts, id.as_ref());
        let logger = pipeline.logger(id.as_ref(), watch::trace(&watching));
        let method = parts.method.clone();
        let path = parts.uri.path().to_owned();
        let mut crossing = self.guards.crossing(&parts);
        let preflight = crossing
            .as_mut()
            .and_then(|crossing| crossing.preflight.take());
        let length = body.as_ref().map(Arrived::length).map_err(|unread| *unread);
        let stopped = self.stopped(&parts, length, routed.pieces, preflight);
        // Only what writes a refusal reads the request again.
        let mut seen = pipeline.writer.as_ref().map(|_| parts.clone());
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
                    self.begin((parts, body), routed, logger.clone(), admits, &mut seen)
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
                reader,
                head: seen.as_ref(),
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
            Ok(asked) => caught(self.guards.limit(asked, logger, carried)).await,
            Err(panic) => Err(panic),
        };
        match held {
            Ok(held) => held.err(),
            Err(panic) => Some(panicked(&panic, logger)),
        }
    }

    /// Asks of `request`, whose body is `length` bytes long, what
    /// [`App::admitting_first`] says is asked before its route is told of, and
    /// then whether its body, read in `pieces` or whole, is within the limit:
    /// the types of what was
    /// asked for it, whose admissions do not run again.
    ///
    /// # Errors
    ///
    /// The answer to `request` in its route's place: of what could not be
    /// taken, of a panic of the application's, which `logger` writes, or of a
    /// body past the limit.
    pub(super) async fn admitted_first(
        &self,
        request: &mut Parts,
        length: usize,
        pieces: bool,
        logger: &Logger,
    ) -> Result<&[TypeId], Answered> {
        let Some(first) = self.first_of(request) else {
            return Ok(&[]);
        };
        let asked = async {
            self.admissions.admit_first(&first.asks, request).await;
            first.take(request, logger, self)
        };
        caught(asked)
            .await
            .unwrap_or_else(|panic| Err(panicked(&panic, logger).answer()))?;
        match self.too_large(request, length, pieces) {
            Some(refusal) => Err(refusal.answer()),
            None => Ok(&first.asks),
        }
    }

    /// The refusal of `request`, whose body is `length` bytes long, where that
    /// is, or is announced, past the limit of what answers it, which reads it in
    /// `pieces` or whole.
    fn too_large(&self, request: &Parts, length: usize, pieces: bool) -> Option<Refusal> {
        let headers = &request.headers;
        if pieces {
            self.pipeline.outsized(headers)
        } else {
            self.pipeline.oversized(headers, length)
        }
    }

    /// The answer to the request of `request` with a body of `length`
    /// bytes, or of one that was not read, that its guards give before any
    /// route or rate limit is asked, where they give one: its refusal where
    /// it was sent elsewhere, its body is past the limit or was not read,
    /// and else the answer to its `preflight`, where it is a browser's.
    ///
    /// What answers it reads its body in `pieces`, or whole.
    ///
    /// Where the application asks who sent it before its route is told of,
    /// its body is held to the limit after that, as the limit is its route's
    /// and would tell a stranger of it.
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
        pieces: bool,
        preflight: Option<Result<http::HeaderMap, crate::CorsRefused>>,
    ) -> Option<Answered> {
        if let Err(refusal) = self.guards.here(request) {
            return Some(refusal.answer());
        }
        if self.first_of(request).is_none()
            && let Some(refusal) = self.too_large(request, length.unwrap_or_default(), pieces)
        {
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

    /// The answer of what `routed` found to the request of `parts` and its
    /// body, which logs through `logger`, once what
    /// [`App::admitting_first`] takes of it was taken, each admission that is read of it put beside it what it found,
    /// each [`App::before`] let it past and `admits`, where there is one, let
    /// it in, and its route's template, or none where the handler is
    /// [`App::fallback`]'s; the answer of what could not be taken, with no
    /// template, or of a `before`, in the handler's place; or the refusal of a
    /// path nothing answers, of `admits`, or of a request any of them panicked
    /// at, whose route is known all the same. `seen`, where the application
    /// writes its own refusals, is the request as each admission left it.
    async fn begin(
        &self,
        (mut parts, arrived): (Parts, Arrived),
        routed: Routed<'_, C>,
        logger: Logger,
        admits: Option<Admits<'_>>,
        seen: &mut Option<Parts>,
    ) -> Result<(Answered, Option<Arc<PathTemplate>>), Refusal> {
        let limits = self.pipeline.limits;
        let first = self.admitted_first(&mut parts, arrived.length(), routed.pieces, &logger);
        let first = first.await;
        see(seen, &parts);
        let asked = match first {
            Ok(asked) => asked,
            Err(answered) => return Ok((answered, None)),
        };
        let body = match (arrived, routed.pieces) {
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
        let (answers, template) = match routed.found {
            Found::Route(route) => (&route.handler, Some(Arc::clone(&route.template))),
            Found::Unrouted => (self.fallback.as_ref().ok_or(Refusal::NotFound)?, None),
            Found::Unallowed(allowed) => return Err(Refusal::MethodNotAllowed { allowed }),
        };
        let values = routed.values;
        let work = async {
            let connecting = admits.map_or(&[][..], |_| &self.connecting);
            let asks = [answers.asks.as_slice(), connecting];
            self.admissions.admit(&asks, asked, &mut parts).await;
            see(seen, &parts);
            if let Err(answered) = self.middleware.before(&mut parts).await {
                return Ok(answered);
            }
            if let Some(admits) = admits {
                admits(&parts)?;
            }
            if self.pipeline.streams {
                parts.extensions.insert(Streamed);
            }
            #[cfg(feature = "idempotency")]
            if !self.pipeline.asking.is_empty() {
                parts.extensions.insert(self.pipeline.forms());
            }
            let logger = logger.clone();
            let shown = Arc::clone(&self.pipeline.shown);
            let incoming = Incoming::new(
                parts,
                body.into(),
                template.clone(),
                values,
                logger,
                limits,
                shown,
            );
            Ok::<Answered, Refusal>((answers.handler)(incoming, &self.context).await)
        };
        let answered = match caught(work).await {
            Ok(answered) => answered?,
            Err(panic) => panicked(&panic, &logger).answer(),
        };
        Ok((answered, template))
    }
}
