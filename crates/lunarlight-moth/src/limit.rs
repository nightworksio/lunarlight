//! Limits on the requests an application is sent, kept in a store every
//! instance of it shares.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use http::request::Parts;
use lunarlight_clock::Clock;
use lunarlight_http::quota::{Policy, Standing};
use lunarlight_port::Boxed;
use lunarlight_store::{Kv, Limit, Limiter, Mode, RecordError, Verdict};

use crate::carried::Carried;
use crate::log::Logger;
use crate::peer::Peer;
use crate::refusal::Refusal;

/// What a limit does with a request it cannot count: where its store does
/// not answer, or where every try at its bucket lost to other writers.
///
/// No answer is right for every limit, so each says its own: one that
/// guards a sign-in against guessing holds even then, as a guess let
/// through is what it is there to stop; one that keeps a client from
/// taking more than its share lets the request through, as refusing every
/// client while a store is down is worse than serving one too many. A
/// bucket that every try lost on is one many requests wrote at once, and
/// where it is shared, as a limit on everyone's is, most of them were
/// other clients', so a lost race says nothing of the one that lost it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fails {
    /// The request goes, as though the limit were not there, and the
    /// application's log says why it was not counted. Over a store whose
    /// reads lag behind its writes that is every request that comes while
    /// they do, so a limit there fails closed.
    Open,
    /// The request is refused: `503`, as
    /// [`Refusal::LimitUnkept`](crate::Refusal::LimitUnkept), where the
    /// store did not answer, and `429`, as
    /// [`Refusal::RateLimited`](crate::Refusal::RateLimited) with a
    /// `Retry-After` of a second and no limit named, where every try at
    /// its bucket lost, as the writers it lost to are done by then.
    Closed,
}

/// Who a request is, to a limit: the subject whose bucket it takes from,
/// or `None` where the limit does not hold it.
type Subject = Box<dyn Fn(&Parts) -> Option<String> + Send + Sync>;

/// A limit, what it does where its store fails, and who it holds each
/// request to be.
struct Guarded {
    limit: Limit,
    fails: Fails,
    subject: Subject,
}

/// A store's limiter with its store and its clock forgotten, as an
/// application keeps it.
trait Limiting: Send + Sync {
    /// What holding a request of `cost` to `chain` came to.
    fn limit<'a>(
        &'a self,
        chain: &'a [(&'a Limit, &'a str)],
        cost: u32,
    ) -> Boxed<'a, Result<Verdict, RecordError>>;
}

impl<K: Kv + Send, C: Clock + Send> Limiting for Limiter<K, C> {
    fn limit<'a>(
        &'a self,
        chain: &'a [(&'a Limit, &'a str)],
        cost: u32,
    ) -> Boxed<'a, Result<Verdict, RecordError>> {
        Box::pin(self.admit(chain, cost))
    }
}

/// The limits on the requests an application is sent, each a token bucket
/// per subject kept in a store through `lunarlight-store`'s [`Limiter`],
/// so that every instance of the application counts against the same.
///
/// Each limit holds a request to the subject a function of the
/// application's makes of it: its client's address, as
/// [`Peer::subject_of`](crate::Peer::subject_of) gives it, the account it
/// signs in to, or nothing, for a limit on everyone at once; and a limit
/// that makes none of a request does not hold it, which is how a limit
/// holds one route alone. A request is held to every limit that holds it,
/// in the order they were added, and goes only where each lets it; one a
/// limit refuses is answered `429`, as
/// [`Refusal::RateLimited`](crate::Refusal::RateLimited), with a
/// `Retry-After` of the wait in whole seconds, rounded up, and costs the
/// limits before it nothing.
///
/// An answer says what the limits that counted its request allow, in a
/// `RateLimit-Policy`, and in a `RateLimit` what is left of the one nearest
/// its end and in how many seconds it is whole again, or, past it, in how
/// many a request goes: the fields of the IETF draft that
/// `lunarlight_http::quota::DRAFT` names, each limit by its own name, which
/// a client then reads. [`RateLimits::untold`] leaves them out.
///
/// A browser's preflight costs a limit nothing, and nor does a request
/// the guards before it refuse: a preflight is the browser's own, sent
/// before the request it means to send, which is counted, so counting it
/// as well would halve what a page of another origin may send.
///
/// Where a request cannot be counted, as the store does not answer or
/// every try at a bucket lost to other writers, each limit does as its
/// [`Fails`] says: the request is refused where a limit that holds it
/// fails closed, and goes otherwise.
///
/// A request costs one. One that asks for several things at once, as a
/// batch of calls does, is counted for each by the handler that reads it,
/// with [`Incoming::costing`](crate::Incoming::costing).
///
/// ```
/// use std::time::Duration;
///
/// use http::request::Parts;
/// use lunarlight_moth::{Fails, Peer, RateLimits};
/// use lunarlight_store::{Limit, Limiter, Rate};
/// use lunarlight_testkit::{FakeKv, StoppedClock};
///
/// /// The client a sign-in is sent from: the one route a guess is made at.
/// fn signing_in(request: &Parts) -> Option<String> {
///     (request.uri.path() == "/sign-in").then(|| Peer::subject_of(request)).flatten()
/// }
///
/// let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), vec!["limits".to_owned()]);
/// let per_client = Limit::new("per-client", Rate::every(Duration::from_millis(100)).burst(50));
/// let sign_in = Limit::new("sign-in", Rate::every(Duration::from_secs(60)).burst(5));
/// let limits = RateLimits::new(limiter)
///     .limit(per_client, Fails::Open, Peer::subject_of)
///     .limit(sign_in, Fails::Closed, signing_in);
/// assert_eq!(format!("{limits:?}"), r#"RateLimits { limits: ["per-client", "sign-in"], .. }"#);
/// ```
pub struct RateLimits {
    limiter: Box<dyn Limiting>,
    limits: Vec<Guarded>,
    /// Whether an answer says what is left of them.
    told: bool,
}

/// The subjects a request was found to be: each limit that holds it, by
/// its place, and the subject it holds the request to; and whether a limit
/// held it to none where its host put no client beside it.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    subjects: Vec<(usize, String)>,
    peerless: bool,
}

/// The limits that counted a request, and the subjects it was to them: what
/// more of its work is counted by.
pub(crate) struct Counting {
    limits: Arc<RateLimits>,
    asked: Asked,
}

/// Counts `more` against each limit of `counting` again, writing through
/// `logger`, the request's, and holding what is left of them in `carried`.
///
/// # Errors
///
/// As [`RateLimits::admit`] says, of the first set that refuses.
pub(crate) async fn costing(
    counting: &[Arc<Counting>],
    more: u32,
    logger: &Logger,
    carried: &Carried,
) -> Result<(), Refusal> {
    for counted in counting {
        let Counting { limits, asked } = &**counted;
        limits.count(asked, more, logger, Some(carried)).await?;
    }
    Ok(())
}

impl RateLimits {
    /// No limits yet, each to be kept through `limiter`: its store, the
    /// prefix its keys are kept under, and the clock its buckets are
    /// judged by.
    #[must_use]
    pub fn new<K, C>(limiter: Limiter<K, C>) -> Self
    where
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
    {
        Self {
            limiter: Box::new(limiter),
            limits: Vec::new(),
            told: true,
        }
    }

    /// The same, holding each request that `subject` makes a subject of to
    /// `limit` by that subject, after the limits added before, and doing
    /// as `fails` says where the store does not answer.
    #[must_use]
    pub fn limit(
        mut self,
        limit: Limit,
        fails: Fails,
        subject: impl Fn(&Parts) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.limits.push(Guarded {
            limit,
            fails,
            subject: Box::new(subject),
        });
        self
    }

    /// The same, no answer saying what the limits allow or what is left of
    /// them: a `429` names its wait in a `Retry-After` alone.
    ///
    /// The fields tell whoever asks how a limit is built and how near its
    /// end a subject is, which a limit against guessing, or one a subject
    /// shares with others, may rather keep to itself.
    #[must_use]
    pub fn untold(mut self) -> Self {
        self.told = false;
        self
    }

    /// The subjects the request of `request` is to its limits.
    pub(crate) fn asked(&self, request: &Parts) -> Asked {
        let subjects: Vec<(usize, String)> = self
            .limits
            .iter()
            .enumerate()
            .filter_map(|(place, guarded)| {
                (guarded.subject)(request).map(|subject| (place, subject))
            })
            .collect();
        let peerless = subjects.len() < self.limits.len() && Peer::of(request).is_none();
        Asked { subjects, peerless }
    }

    /// Whether a limit holds the request of `asked` to no subject.
    pub(crate) fn misses(&self, asked: &Asked) -> bool {
        asked.subjects.len() < self.limits.len()
    }

    /// The subjects the request of `request` is to its limits, each
    /// counted for the route of `template` alone.
    ///
    /// The template is written before the subject with its length, so no
    /// subject of one route reads as a subject of another whose template
    /// starts as its does.
    pub(crate) fn asked_at(&self, request: &Parts, template: &str) -> Asked {
        let mut asked = self.asked(request);
        for (_, subject) in &mut asked.subjects {
            *subject = format!("{} {template} {subject}", template.len());
        }
        asked
    }

    /// Holds the request that `asked` says is each subject to its limits, as
    /// [`count`](Self::count) says, at a cost of one, and keeps in `carried`
    /// what more of its work is counted by.
    ///
    /// A limit that holds a request to no subject where its host put no
    /// client beside it may be one that holds a client by its address, and
    /// then holds nobody: the log says so, once for the request.
    ///
    /// # Errors
    ///
    /// As [`count`](Self::count) says.
    pub(crate) async fn admit(
        self: &Arc<Self>,
        asked: Asked,
        logger: &Logger,
        carried: Option<&Carried>,
    ) -> Result<(), Refusal> {
        if asked.peerless {
            logger.warning(
                "the request has no client beside it, so a rate limit that holds a client by its address holds nobody",
            );
        }
        self.count(&asked, 1, logger, carried).await?;
        if let Some(carried) = carried {
            let limits = Arc::clone(self);
            carried.counting(Counting { limits, asked });
        }
        Ok(())
    }

    /// Takes `cost` from the bucket of each subject `asked` says a request
    /// is, writing through `logger`, the request's, where it could not be
    /// counted, and holding what is left of them in `carried` where it was.
    ///
    /// The limits are asked as one chain. Where it cannot be counted, those
    /// that fail closed are asked again alone, as the chain says no more
    /// than that one of them failed: the request goes where they let it,
    /// and is refused where they fail again. What a chain took is given
    /// back where it fails, so a request asked twice is counted once, but by
    /// a limit whose count the store may have kept without an answer.
    ///
    /// A store that does not answer and a bucket every try at which lost
    /// to other writers are what a limit's [`Fails`] decides, and the log
    /// says which it was. A bucket that cannot be read or written will not
    /// be by trying again, so the request is refused as a limit that could
    /// not be kept, whatever the limit fails as.
    ///
    /// # Errors
    ///
    /// [`Refusal::RateLimited`] where a limit refuses it, or every try at
    /// the bucket of a limit that fails closed lost to other writers, and
    /// [`Refusal::LimitUnkept`] where a limit could not be kept.
    async fn count(
        &self,
        asked: &Asked,
        cost: u32,
        logger: &Logger,
        carried: Option<&Carried>,
    ) -> Result<(), Refusal> {
        let carried = carried.filter(|_| self.told);
        let holding: Vec<(&Guarded, &str)> = asked
            .subjects
            .iter()
            .filter_map(|(place, subject)| {
                self.limits
                    .get(*place)
                    .map(|guarded| (guarded, subject.as_str()))
            })
            .collect();
        if holding.is_empty() {
            return Ok(());
        }
        let fault = match self.held(&holding, cost, carried).await {
            Ok(held) => return held,
            Err(
                fault @ (RecordError::Store(_)
                | RecordError::Unsettled(_)
                | RecordError::Contended { .. }),
            ) => fault,
            Err(fault) => return Err(Refusal::LimitUnkept { fault }),
        };
        let what = if matches!(fault, RecordError::Contended { .. }) {
            "every try at a bucket of the rate limits lost to other writers"
        } else {
            "the store of the rate limits failed"
        };
        logger.warning(&format!(
            "{what}, and each limit that holds the request did as it fails: {fault}"
        ));
        let closed: Vec<(&Guarded, &str)> = holding
            .iter()
            .copied()
            .filter(|(guarded, _)| guarded.fails == Fails::Closed)
            .collect();
        if closed.len() == holding.len() {
            return Err(unkept(fault));
        }
        if closed.is_empty() {
            return Ok(());
        }
        match self.held(&closed, cost, carried).await {
            Ok(held) => held,
            Err(fault) => Err(unkept(fault)),
        }
    }

    /// What `chain` makes of a request of `cost`: whether it goes, or the
    /// refusal of the limit that decided; and what is left of it, held in
    /// `carried`.
    ///
    /// # Errors
    ///
    /// The store's, where it failed.
    async fn held(
        &self,
        chain: &[(&Guarded, &str)],
        cost: u32,
        carried: Option<&Carried>,
    ) -> Result<Result<(), Refusal>, RecordError> {
        let pairs: Vec<(&Limit, &str)> = chain
            .iter()
            .map(|(guarded, subject)| (&guarded.limit, *subject))
            .collect();
        let verdict = self.limiter.limit(&pairs, cost).await?;
        let decided = verdict.limit().and_then(|place| chain.get(place));
        if let Some(carried) = carried {
            let policies = pairs.iter().filter_map(|(limit, _)| policy(limit));
            let limit = decided.map(|(guarded, _)| &guarded.limit);
            let standing = limit
                .filter(|limit| policy(limit).is_some())
                .map(|limit| standing(limit, &verdict));
            carried.counted(policies, standing);
        }
        if verdict.admitted() {
            return Ok(Ok(()));
        }
        Ok(Err(Refusal::RateLimited {
            limit: decided.map(|(guarded, _)| guarded.limit.name().to_owned()),
            wait: verdict.wait(),
        }))
    }
}

/// What `limit` allows, as an answer says it: how many requests, and in how
/// long, a bucket's time to fill from empty or a window's length. None where
/// it limits nothing, as neither takes any time.
fn policy(limit: &Limit) -> Option<Policy> {
    let (quota, window) = match limit.mode() {
        Mode::Bucket(rate) => {
            let burst = rate.burst.max(1);
            (burst, rate.every.saturating_mul(burst))
        }
        Mode::Window(window) => (window.holds.max(1), window.length),
    };
    (!window.is_zero()).then(|| Policy::new(limit.name(), u64::from(quota)).window(window))
}

/// What `verdict` leaves of `limit`, which decided it: how many
/// requests, and how long until it is whole again, or, for a request it
/// refused, until the next one goes, which is its `Retry-After`.
fn standing(limit: &Limit, verdict: &Verdict) -> Standing {
    let standing = Standing::new(limit.name(), u64::from(verdict.remaining()));
    let window = if verdict.admitted() {
        Some(verdict.full_in())
    } else {
        verdict.wait()
    };
    window.into_iter().fold(standing, Standing::window)
}

/// The refusal of a request a limit that fails closed could not count as
/// `fault` says: past a limit, to be sent again in a second, where every
/// try at its bucket lost to other writers, and a limit not kept
/// otherwise.
fn unkept(fault: RecordError) -> Refusal {
    match fault {
        RecordError::Contended { .. } => Refusal::RateLimited {
            limit: None,
            wait: Some(Duration::from_secs(1)),
        },
        fault => Refusal::LimitUnkept { fault },
    }
}

/// Its limits by name; the store, the clock and the prefix are the
/// application's to show.
impl fmt::Debug for RateLimits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self
            .limits
            .iter()
            .map(|guarded| guarded.limit.name())
            .collect();
        f.debug_struct("RateLimits")
            .field("limits", &names)
            .finish_non_exhaustive()
    }
}
