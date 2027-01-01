//! A request that is sent twice and carried out once, by the
//! `Idempotency-Key` it names the attempt by, as the IETF's
//! draft-ietf-httpapi-idempotency-key-header-09 describes one.

mod finishing;

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use http::header::{CACHE_CONTROL, HeaderName, RETRY_AFTER};
use http::request::Parts;
use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_clock::{Clock, DynTimer, Timer};
use lunarlight_http::idempotency::HEADER;
use lunarlight_http::{Headers, IdempotencyKey, Keyed};
use lunarlight_port::{Boxed, Raced, first};
#[cfg(feature = "problem")]
use lunarlight_problem::Problem;
use lunarlight_rand::Random;
use lunarlight_said::Sentence;
use lunarlight_store::{Begun, Claim, Done, Fleeting, Kv, Once, OnceBounds, StoreError, Waited};

use self::finishing::Finishing;
use crate::answer::{Answer, Answered, Outcome, Response};
use crate::app::Erased;
use crate::carried::{Carried, cache_control};
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::forms::Forms;
use crate::handler::Answering;
use crate::incoming::Incoming;
use crate::lasting::Lasting;
use crate::later::{Leave, Place, need};
use crate::messages;
#[cfg(feature = "compression")]
use crate::packed::left_plain;
use crate::panics::{Panicked, caught};
use crate::reader::{Reader, Reading};
use crate::refusal::{Refusal, whole_seconds};
use crate::stream::write::Streamed;
use crate::wiring::Wiring;

/// The headers of an answer that are left out of what is kept of it: the
/// cookies it sets, which are one browser's once, and what says of one
/// connection or of the moment it was sent.
const LEFT_OUT: [&str; 7] = [
    "set-cookie",
    "connection",
    "content-length",
    "date",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// How long a request first waits before it asks again after the first of its key,
/// and the longest it waits between two times it asks. Each wait is twice the one
/// before, so that one under way for long is not asked after for every moment.
const FIRST_PAUSE: Duration = Duration::from_millis(50);
const LONGEST_PAUSE: Duration = Duration::from_secs(1);

/// The request's own timer, which its host hands over and one that waits for the
/// first of its key waits by.
#[derive(Clone)]
pub(crate) struct Waits(pub(crate) Arc<dyn DynTimer + Send>);

/// What answers the request a key names, its context bound.
type Run = Arc<dyn Fn(Incoming) -> Answering + Send + Sync>;

/// What tells the request of a caller from another under its key.
type Fingerprint = Box<dyn Fn(&str, &Incoming) -> Vec<Vec<u8>> + Send + Sync>;

/// What a caller's key is held to, read at each request.
type Bounds = Box<dyn Fn(&str, &Incoming) -> IdempotencyBounds + Send + Sync>;

/// Whether an answer of a status that says the work failed is given again.
type Again = Box<dyn Fn(StatusCode) -> bool + Send + Sync>;

/// Who a request is sent by, `None` where nobody is named, or the answer to
/// one that does not say.
type Caller = Box<dyn Fn(&Incoming) -> Result<Option<String>, Answered> + Send + Sync>;

/// A store's [`Once`] with its store, its clock and its source forgotten,
/// as a group keeps it.
trait Repeating: Send + Sync {
    /// What asking as `asked` says for the work of `request` came to, by one that
    /// waited for `waited`, where it did.
    fn ask<'a>(
        &'a self,
        asked: &'a Asked,
        request: &'a [&'a [u8]],
        waited: Option<&'a Waited>,
    ) -> Boxed<'a, Result<Begun, StoreError>>;

    /// Holds the key of `claim` for longer, as its work runs still.
    fn renew<'a>(&'a self, claim: &'a Claim) -> Boxed<'a, Result<bool, StoreError>>;

    /// Says what became of the work of `claim`.
    fn say(&self, claim: Claim, done: Done) -> Boxed<'_, Result<bool, StoreError>>;
}

impl<K: Kv + Send, C: Clock + Send, R: Random + Send> Repeating for Once<K, C, R> {
    fn ask<'a>(
        &'a self,
        asked: &'a Asked,
        request: &'a [&'a [u8]],
        waited: Option<&'a Waited>,
    ) -> Boxed<'a, Result<Begun, StoreError>> {
        let bounds = asked.bounds.unwrap_or(self.bounds());
        let bounds = if asked.frees {
            bounds.freeing()
        } else {
            bounds
        };
        let (caller, key) = (asked.caller.as_str(), asked.key.as_str());
        Box::pin(async move {
            match waited {
                Some(first) => self.begin_after(first, caller, key, request, bounds).await,
                None => self.begin_within(caller, key, request, bounds).await,
            }
        })
    }

    fn renew<'a>(&'a self, claim: &'a Claim) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(Self::renew(self, claim))
    }

    fn say(&self, claim: Claim, done: Done) -> Boxed<'_, Result<bool, StoreError>> {
        Box::pin(self.settle(claim, done))
    }
}

/// What the key of one caller is held to, as [`Idempotent::bounds`] reads it at
/// each request: how long it is kept, how long its work is thought to take and how
/// long an answer is kept, as `lunarlight-store`'s [`OnceBounds`] says, and how long
/// one sent again waits for the first.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_moth::IdempotencyBounds;
/// use lunarlight_store::OnceBounds;
///
/// let kept = OnceBounds::new().keeping(Duration::from_secs(3_600));
/// let bounds = IdempotencyBounds::new(kept).waiting(Duration::from_secs(10));
/// assert_ne!(bounds, IdempotencyBounds::new(kept));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdempotencyBounds {
    once: OnceBounds,
    waiting: Duration,
}

impl IdempotencyBounds {
    /// A key held to `once`, and one sent again not waiting for the first.
    #[must_use]
    pub const fn new(once: OnceBounds) -> Self {
        Self {
            once,
            waiting: Duration::ZERO,
        }
    }

    /// The same, one sent again waiting up to `most` for the first, as
    /// [`Idempotent::waiting`] says.
    #[must_use]
    pub const fn waiting(mut self, most: Duration) -> Self {
        self.waiting = most;
        self
    }
}

/// Requests that are sent again and carried out once: what
/// [`Group::idempotent`](crate::Group::idempotent) holds the routes of a
/// group to.
///
/// A client that was not answered cannot know whether its payment was made.
/// It sends the request again with the same `Idempotency-Key`, and is given
/// the answer the first had, and nothing is done.
///
/// # What a request is answered
///
/// - One with no key is `400`, unless [`optional`](Self::optional) lets it
///   past, and one whose key cannot be read, or that names two, is `400`
///   whatever the group says.
/// - The first of its key is carried out and answered.
/// - One sent again is answered as the first was.
/// - One whose key was used for another request is `422`. Two requests are
///   one where their method, their path, their query and their body are, to
///   the byte, unless [`fingerprint`](Self::fingerprint) says otherwise.
/// - One whose first is still under way is `409`, with a `Retry-After`, or
///   waits for it where [`waiting`](Self::waiting) says so.
/// - One whose first was begun and never answered, or answered with what is
///   not given twice, is `409`, and so is each after it until the key ends.
/// - One whose key could not be looked up is `503`, and nothing is done.
///
/// A `GET`, a `HEAD`, an `OPTIONS`, a `TRACE`, a `PUT` and a `DELETE` are
/// sent again with no harm (RFC 9110, section 9.2.2), and are let past
/// without a key.
///
/// # Whose key it is
///
/// A key is no credential, and a client chooses its own. So each belongs to
/// whoever sent it, whom `caller` names of what a handler could take: a
/// session or a bearer token, which an admission put beside the request, and
/// never what the request says of itself. Nobody reads another's answer by
/// guessing a key.
///
/// A request that does not hold what `caller` takes is refused as a handler
/// that takes it refuses it, and one `caller` names nobody of is `403`. An
/// application that gives its routes no such thing does not start.
///
/// It is asked after the guards, the limits and the middleware of every
/// group the route is in, so an answer is given again only to who may still
/// have it.
///
/// # What is kept
///
/// An answer that says the work was done, a `2xx` or a `3xx`, is kept with
/// its headers, for as long as the [`Once`] keeps a key, a day unless it is
/// told otherwise. Security headers, limits and a request's id are each
/// answer's own.
///
/// # What is never kept
///
/// Of an answer that is kept, whatever the group says: `Set-Cookie`, which is one
/// browser's once; each header whose value its handler marked sensitive, with
/// `HeaderValue::set_sensitive`, such as one that hands out a token; and what says of one
/// connection or one moment, `Connection`, `Content-Length`, `Date`, `Trailer`,
/// `Transfer-Encoding` and `Upgrade`. Its body is kept as it is, so a secret in it is kept
/// too.
///
/// What is kept is the plain answer, whether or not the first was packed for
/// its client, and one given again is never packed: what its handler said of
/// the secrets it holds is not kept beside it.
///
/// An answer that is not to be given twice is not kept, and whoever asks
/// again learns that the work was done: one longer than the [`Once`] keeps,
/// one whose handler wrote `Cache-Control: no-store` or one that cannot be
/// read, and one with a `Nonce`. A handler whose answer holds a secret shown
/// once writes `no-store`. [`keeping_no_store`](Self::keeping_no_store) keeps such an
/// answer in this process's memory alone.
///
/// The answers are in the store as they were sent, a refusal's page among them
/// where those are kept, so a store others read is wrapped in
/// `lunarlight-store`'s `Sealed`.
///
/// # When the work failed
///
/// The promise is that nothing is done twice, so a key is freed only where
/// nothing was done:
///
/// - A `4xx`, a refusal of an extractor among them, says that nothing was,
///   and frees the key: the client mends its request and sends it again. A
///   handler that did something answers no `4xx`.
/// - A `5xx` says nothing of what was done. It is never given again, and its
///   key is held until its end. Where the application's handlers do their
///   work in a transaction that a `5xx` rolls back,
///   [`rolling_back`](Self::rolling_back) says so and frees it.
/// - A handler that panics, a client that goes away and a process that ends
///   leave the key held as well, whatever the group says: nobody was there
///   to say what was done. [`finishing`](Self::finishing) has the work go on
///   where the client goes away, and [`freeing_broken`](Self::freeing_broken)
///   frees the key of what broke off.
/// - Work that runs still holds its key however long it takes, past its end too, and
///   is never done beside itself: one sent again is `409`, `idempotency_key_unsettled`,
///   once it takes longer than [`Once::working`] says. Over another process it is held
///   by the request's timer, so by every host's.
/// - A store that fails as the answer is written leaves it held too. The
///   client has its answer, and the log says why it is not given again.
///
/// ```
/// use std::sync::Arc;
/// use std::task::Poll;
///
/// use http::request::Parts;
/// use lunarlight_moth::{Admission, App, Extract, Group, Idempotent, Incoming, Need, Refusal, Wiring};
/// use lunarlight_store::Once;
/// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
///
/// /// The account that sent a request, which [`Accounts`] puts beside it.
/// #[derive(Clone)]
/// struct Account(String);
///
/// /// An admission that lets in whoever shows a pass of an account.
/// struct Accounts;
///
/// impl Admission for Accounts {
///     fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
///         if request.headers.get("x-pass").is_some_and(|pass| pass == "7-hunter2") {
///             request.extensions.insert(Account("7".to_owned()));
///         }
///         std::future::ready(())
///     }
/// }
///
/// impl<C> Extract<C> for Account {
///     type Refused = Refusal;
///
///     fn wiring() -> Wiring {
///         Wiring::of(Need::admission::<Accounts>("an account", "`Accounts`"))
///     }
///
///     fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
///         incoming.extensions().get::<Self>().cloned().ok_or(Refusal::NotFound)
///     }
/// }
///
/// let keys = vec!["once".to_owned()];
/// let once = Once::new(FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1), keys);
/// let payments = Group::new("/payments").idempotent(Idempotent::new(once, |Account(id): Account| Some(id)));
/// let app = App::new(()).admitting(Accounts).group(payments, |app| app.post("", || async { "paid" }))?;
///
/// let sent = |key: Option<&str>| -> Result<u16, Box<dyn std::error::Error>> {
///     let mut request = http::Request::post("/payments").header("x-pass", "7-hunter2");
///     if let Some(key) = key {
///         request = request.header("idempotency-key", key);
///     }
///     let request = request.body(Vec::<u8>::new())?;
///     let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
///         return Err("a store in memory answers at once".into());
///     };
///     Ok(answer.status().as_u16())
/// };
/// assert_eq!(sent(None)?, 400);
/// assert_eq!(sent(Some("attempt-1"))?, 200);
/// assert_eq!(sent(Some("attempt-1"))?, 200);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Idempotent {
    once: Box<dyn Repeating>,
    caller: Caller,
    /// What `caller` takes is wired to.
    wired: fn() -> Wiring,
    optional: bool,
    rolls_back: bool,
    finishing: bool,
    /// Whether work that broke off frees its key.
    frees: bool,
    /// Whether an answer that says `no-store` is kept.
    keeps_no_store: bool,
    /// How long one sent again waits for the first.
    waiting: Duration,
    again: Option<Again>,
    fingerprint: Option<Fingerprint>,
    bounds: Option<Bounds>,
}

/// What it lets past and frees: the store and whom it finds a caller by
/// show as nothing.
impl fmt::Debug for Idempotent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Idempotent")
            .field("optional", &self.optional)
            .field("rolls_back", &self.rolls_back)
            .field("finishing", &self.finishing)
            .field("waiting", &self.waiting)
            .finish_non_exhaustive()
    }
}

impl Idempotent {
    /// Requests whose keys are kept through `once`, each the key of whom
    /// `caller` says sent it, of an `E` taken from the request as a handler
    /// takes one.
    #[must_use]
    pub fn new<K, C, R, E>(
        once: Once<K, C, R>,
        caller: impl Fn(E) -> Option<String> + Send + Sync + 'static,
    ) -> Self
    where
        K: Kv + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static,
        E: Extract<()> + 'static,
    {
        let context = Arc::new(());
        let caller = move |incoming: &Incoming| match E::extract(incoming, &context) {
            Ok(taken) => Ok(caller(taken)),
            Err(refused) => Err(refused.answer()),
        };
        Self {
            once: Box::new(once),
            caller: Box::new(caller),
            wired: E::wiring,
            optional: false,
            rolls_back: false,
            finishing: false,
            frees: false,
            keeps_no_store: false,
            waiting: Duration::ZERO,
            again: None,
            fingerprint: None,
            bounds: None,
        }
    }

    /// The same, an answer that says `Cache-Control: no-store` kept and given again as
    /// any other is: for an application that writes it on every answer, for browsers and
    /// proxies, and whose own record of what it answered is another matter.
    ///
    /// The header asks that nothing of the answer be written to a disk, so it takes a
    /// [`Once`] over a store that is [`Fleeting`] alone, as `lunarlight-store`'s `MemoryKv`
    /// is: what it holds is this process's, and gone with it. In a store that outlives the
    /// process the body would be at rest as it was sent, for as long as its key is kept: a
    /// token shown once, or whatever a handler wrote the header for. An application over
    /// such a store does not compile, a `Sealed` one on a disk too.
    ///
    /// It is given again with the header, to whoever sent the first alone. What is
    /// [never kept](Self#what-is-never-kept) is not kept here either.
    #[must_use]
    pub fn keeping_no_store<K, C, R, E>(
        once: Once<K, C, R>,
        caller: impl Fn(E) -> Option<String> + Send + Sync + 'static,
    ) -> Self
    where
        K: Kv + Fleeting + Send + 'static,
        C: Clock + Send + 'static,
        R: Random + Send + 'static,
        E: Extract<()> + 'static,
    {
        Self {
            keeps_no_store: true,
            ..Self::new(once, caller)
        }
    }

    /// The same, a request with no key carried out as though its route asked
    /// for none: for clients that are yet to send one. A client that sends
    /// it twice has it done twice.
    #[must_use]
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// The same, a `5xx` freeing its key as a `4xx` does, so that a client
    /// may try again: for handlers that leave nothing done behind one.
    ///
    /// A handler that reached another service before it failed left
    /// something done, whatever its own database rolled back.
    #[must_use]
    pub fn rolling_back(mut self) -> Self {
        self.rolls_back = true;
        self
    }

    /// The same, work that broke off before it was answered freeing its key: a handler
    /// that panicked, and work that was let go of as its client went away, its deadline
    /// passed or its host stopped. Whoever waits for it is answered as it was, with the
    /// `500` of a panic or a `409`, and the next that is sent is carried out.
    ///
    /// It is for handlers that do nothing by halves, or whose callers would rather do a
    /// thing twice than not at all: nobody was there to say how far it came. Work that
    /// runs still frees nothing, however long it takes.
    ///
    /// Work that was let go of is known to be by the process that did it. To another over
    /// the same store, and once the process ended, its key is held until its end.
    #[must_use]
    pub const fn freeing_broken(mut self) -> Self {
        self.frees = true;
        self
    }

    /// The same, one sent again while the first is under way waiting up to
    /// `most` for it, and given its answer, in place of a `409` at once.
    ///
    /// It asks the store now and then, a twentieth of a second apart at first and
    /// a second at last, so the first may be another process's. What it learns is
    /// what it would be told had it been sent then: the answer, or that the first's
    /// is not given twice; and a first that did nothing frees the key, so the one
    /// that waited is carried out. One still under way after `most` is `409`.
    ///
    /// A first that never ends, and one whose process stopped, is waited for no
    /// longer than its work is thought to take, as [`Once::working`] says, and is
    /// then not known: `409`. So work that may take longer is to say so there.
    ///
    /// One that waits holds its connection, and its place in the host, all the
    /// while: keep `most` under the time the host gives an answer. It waits by the
    /// timer its host hands over with [`App::answer_from`](crate::App::answer_from),
    /// and a request handed over with none does not wait.
    #[must_use]
    pub const fn waiting(mut self, most: Duration) -> Self {
        self.waiting = most;
        self
    }

    /// The same, the work of a request going on where its client goes away before
    /// it is answered, so that its answer is there when it is sent again.
    ///
    /// A host lets go of a request whose client hung up, and of its handler with it,
    /// wherever it was. Here the work is left in the place for it that the
    /// application's [`Later`](crate::Later) bounds, goes on from where it was, and
    /// is settled as though the client had waited; a job its answer
    /// [wakes](crate::Wake) is run. The place is held before the key is looked up and
    /// until the request is answered, so each request that names a key takes one of
    /// the application's, and one that finds none is `503` with nothing done. One that
    /// waits for the first holds none meanwhile.
    ///
    /// A platform that cuts the work of a client that hung up, as Workers does, is
    /// asked to wait for it by what its host put beside the request, a
    /// [`Lasting`].
    ///
    /// Once its client is gone, the work has the deadline of the `Later`, and the
    /// grace of a host that stops. Work cut by either leaves its key held, which the
    /// log says. So does a process that is killed. An application handed no `Later`
    /// does not start.
    #[must_use]
    pub const fn finishing(mut self) -> Self {
        self.finishing = true;
        self
    }

    /// The same, an answer that says the work failed, a `4xx` or a `5xx`, given
    /// again as a `2xx` is where `again` says so of its status: `|_| true` for
    /// every answer.
    ///
    /// It is for a caller that is to learn what its one attempt came to, and not to
    /// have it done anew: a payment that was declined stays so under its key. What is
    /// kept is the page the client was sent, whether its handler answered it, a
    /// refusal of an extractor was written by the application or a problem was. So
    /// what writes a refusal is asked twice of one that is kept.
    ///
    /// It holds what a `2xx` is held to: an answer that says `no-store` is not given
    /// again, and its key is held. A wait its `Retry-After` names is given again as it
    /// was. A refusal of a guard, a limit or a middleware comes before the key is
    /// looked up, and none is kept; neither is a panic's.
    #[must_use]
    pub fn giving_again(
        mut self,
        again: impl Fn(StatusCode) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.again = Some(Box::new(again));
        self
    }

    /// The same, a request told from another under its key by what `parts` says of
    /// it, of whom sent it and the request, in place of its method, path, query and
    /// body: for a body written anew each time it is sent, or one that is told by a
    /// header too.
    ///
    /// Each part is told from the next, so no two lists are one. It is read at each
    /// request, and only a digest of it is kept. What it leaves out may differ and
    /// still be given the first answer, so it holds whatever that depends on. An
    /// application that changes it finds the keys it kept used for other requests.
    #[must_use]
    pub fn fingerprint(
        mut self,
        parts: impl Fn(&str, &Incoming) -> Vec<Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        self.fingerprint = Some(Box::new(parts));
        self
    }

    /// The same, each key held to what `bounds` says of whom sent it and the
    /// request, in place of what the [`Once`] and [`waiting`](Self::waiting) say.
    ///
    /// It is read at each request, so an application may change them as it runs, for
    /// one caller alone. A key that is held keeps the bounds it was begun with.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use lunarlight_moth::{IdempotencyBounds, Idempotent, Peer};
    /// use lunarlight_store::{Once, OnceBounds};
    /// use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
    ///
    /// let keys = vec!["once".to_owned()];
    /// let once = Once::new(FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(1), keys);
    /// let idempotent = Idempotent::new(once, |peer: Option<Peer>| peer.map(|peer| peer.address().to_string()))
    ///     .giving_again(|_| true)
    ///     .bounds(|caller, _| {
    ///         let hours = if caller == "127.0.0.1" { 48 } else { 1 };
    ///         let kept = OnceBounds::new().keeping(Duration::from_secs(hours * 3_600));
    ///         IdempotencyBounds::new(kept).waiting(Duration::from_secs(10))
    ///     });
    /// # drop(idempotent);
    /// ```
    #[must_use]
    pub fn bounds(
        mut self,
        bounds: impl Fn(&str, &Incoming) -> IdempotencyBounds + Send + Sync + 'static,
    ) -> Self {
        self.bounds = Some(Box::new(bounds));
        self
    }

    /// Whether each request to a route held to it names a key.
    pub(crate) const fn keyed(&self) -> Keyed {
        if self.optional {
            Keyed::Optional
        } else {
            Keyed::Required
        }
    }

    /// What a route held to it is given beside what its handler takes.
    pub(crate) fn wiring(&self) -> Wiring {
        let place = if self.finishing {
            Wiring::of(need())
        } else {
            Wiring::nothing()
        };
        (self.wired)()
            .and(place)
            .and(Wiring::whole_body(
                "the fingerprint of an `Idempotency-Key`",
            ))
            .and(Wiring::whole_answer("an answer given again"))
    }

    /// `handler`, asked once for each key.
    pub(crate) fn around<C: Send + Sync + 'static>(
        self: &Arc<Self>,
        handler: Erased<C>,
    ) -> Erased<C> {
        let (idempotent, handler) = (Arc::clone(self), Arc::new(handler));
        Box::new(move |incoming: Incoming, context: &Arc<C>| {
            let (idempotent, handler) = (Arc::clone(&idempotent), Arc::clone(&handler));
            let context = Arc::clone(context);
            // An answer given again is kept whole, so none is written piece by
            // piece.
            let run: Run = Arc::new(move |mut incoming: Incoming| {
                incoming.extensions_mut().remove::<Streamed>();
                handler(incoming, &context)
            });
            Answering::new(async move { idempotent.answered(incoming, run).await })
        })
    }

    /// The answer to `incoming`: what `run` makes of it, where it is the
    /// first of its key, and what became of the first where it is not, once
    /// that is waited for.
    async fn answered(self: &Arc<Self>, mut incoming: Incoming, run: Run) -> Answered {
        let key = match self.key(incoming.headers()) {
            Ok(Some(key)) => key,
            Ok(None) => return run(incoming).await,
            Err(refused) => return refused.answer(),
        };
        let caller = match (self.caller)(&incoming) {
            Ok(Some(caller)) => caller,
            Ok(None) => return IdempotencyRefused::Callerless.answer(),
            Err(answered) => return answered,
        };
        let own = self.bounds.as_ref().map(|own| own(&caller, &incoming));
        let mut left = own.map_or(self.waiting, |own| own.waiting);
        let told_by = self.fingerprint.as_ref();
        let asked = Arc::new(Asked {
            request: told_by.map(|told_by| told_by(&caller, &incoming)),
            bounds: own.map(|own| own.once),
            frees: self.frees,
            caller,
            key,
        });
        let mut waited = None;
        let waits = incoming.extensions().get::<Waits>().cloned();
        let mut pause = FIRST_PAUSE;
        loop {
            let place = match self.place(&incoming) {
                Ok(place) => place,
                Err(refusal) => return refusal.answer(),
            };
            let logger = incoming.logger().clone();
            // The host is told before the key is looked up, as the client may go
            // while it is.
            let lasting = incoming.extensions().get::<Lasting>();
            let lasts = lasting.filter(|_| place.is_some()).map(Lasting::lasts);
            let attempt =
                Arc::clone(self).attempt(Arc::clone(&asked), incoming, Arc::clone(&run), waited);
            let came = match place {
                Some(place) => Finishing::new(attempt, place, lasts, logger).await,
                None => attempt.await,
            };
            let (told, back) = match came {
                Ok(answered) => return answered,
                Err(back) => *back,
            };
            let (Begun::Busy { wait, first }, Some(Waits(timer)), false) =
                (&told, &waits, left.is_zero())
            else {
                return again(told);
            };
            waited = Some(first.clone());
            let length = pause.min(left).min(*wait);
            timer.sleep(length).await;
            left = left.saturating_sub(length);
            pause = pause.saturating_mul(2).min(LONGEST_PAUSE);
            incoming = back;
        }
    }

    /// The place its work is left in where its client goes away, held before
    /// anything is done, where the group says it goes on.
    fn place(&self, incoming: &Incoming) -> Result<Option<Place>, Refusal> {
        if !self.finishing {
            return Ok(None);
        }
        let leave: Leave = incoming.given(need)?;
        Ok(Some(leave.place()?))
    }

    /// Asks for the work of `incoming` as `asked` names it, and does it with
    /// `run` where it is the first: its answer, or what became of the first,
    /// and the request, which nothing was done for. `waited` is the first it waited for.
    async fn attempt(
        self: Arc<Self>,
        asked: Arc<Asked>,
        incoming: Incoming,
        run: Run,
        waited: Option<Waited>,
    ) -> Came {
        let logger = incoming.logger().clone();
        let claim = match self.begun(&asked, &incoming, waited.as_ref()).await {
            Ok(Begun::First(claim)) => claim,
            Ok(told) => return Err(Box::new((told, incoming))),
            Err(error) => {
                logger.warning(&format!(
                    "an idempotency key could not be looked up: {error}"
                ));
                return Ok(IdempotencyRefused::Unavailable.answer());
            }
        };
        let carried = Carried::of(incoming.parts()).cloned();
        let writes = self.again.is_some() || self.frees;
        let writing = writes.then(|| Writing::of(incoming.parts())).flatten();
        let waits = incoming.extensions().get::<Waits>().cloned();
        let work = async { self.held(run(incoming), &claim, waits, &logger).await };
        let (answered, done) = match caught(work).await {
            Ok(answered) => {
                let done = self.done(&answered, carried.as_ref(), writing.as_ref());
                (answered, done)
            }
            Err(panic) => {
                logger.error(&panic.line());
                let answered = Refusal::from(Panicked).answer();
                let done = self.broke(&answered, carried.as_ref(), writing.as_ref());
                (answered, done)
            }
        };
        match self.once.say(claim, done).await {
            Ok(true) => {}
            Ok(false) => logger.warning(
                "an idempotency key ended before its request was answered, so it may be carried out again",
            ),
            Err(error) => logger.warning(&format!(
                "what became of an idempotency key was not kept, so it is held until it ends: {error}"
            )),
        }
        Ok(answered)
    }

    /// The key a request of `headers` names, or none where it names none and
    /// may do so.
    fn key(&self, headers: &HeaderMap) -> Result<Option<IdempotencyKey>, IdempotencyRefused> {
        let sent = headers.get_all(HEADER).iter();
        let sent: Vec<_> = sent.map(|value| (HEADER, value.as_bytes())).collect();
        if sent.is_empty() {
            return if self.optional {
                Ok(None)
            } else {
                Err(IdempotencyRefused::Missing)
            };
        }
        let key = IdempotencyKey::read(&Headers::received_bytes(sent));
        key.map(Some).ok_or(IdempotencyRefused::Unread)
    }

    /// What `work` answers, the key of `claim` held for longer by `waits` for as long as
    /// it runs, so that no other process does it beside this one.
    async fn held(
        &self,
        mut work: Answering,
        claim: &Claim,
        waits: Option<Waits>,
        logger: &Logger,
    ) -> Answered {
        let Some(Waits(timer)) = waits else {
            return work.await;
        };
        loop {
            let holding = async {
                timer.sleep(claim.renewed_within()).await;
                self.once.renew(claim).await
            };
            match first(&mut work, holding).await {
                Raced::One(answered) => return answered,
                Raced::Other(Ok(_)) => {}
                Raced::Other(Err(error)) => logger.warning(&format!(
                    "an idempotency key whose request runs still could not be held for longer: {error}"
                )),
            }
        }
    }

    /// What asking the store for the work of `incoming` came to, as `asked`
    /// names it, by one that waited for `waited`.
    async fn begun(
        &self,
        asked: &Asked,
        incoming: &Incoming,
        waited: Option<&Waited>,
    ) -> Result<Begun, StoreError> {
        let uri = incoming.uri();
        // A query that is empty is not one that is not there.
        let query = uri.query().map(|query| format!("?{query}"));
        let whole = [
            incoming.method().as_str().as_bytes(),
            uri.path().as_bytes(),
            query.as_deref().unwrap_or_default().as_bytes(),
            incoming.body(),
        ];
        let own: Option<Vec<&[u8]>> = asked
            .request
            .as_ref()
            .map(|parts| parts.iter().map(Vec::as_slice).collect());
        let request = own.as_deref().unwrap_or(&whole);
        self.once.ask(asked, request, waited).await
    }

    /// What `answered` says became of the work. A refusal and a problem that are
    /// given again are kept as `writing` writes them.
    fn done(
        &self,
        answered: &Answered,
        carried: Option<&Carried>,
        writing: Option<&Writing>,
    ) -> Done {
        let status = match &answered.0 {
            Outcome::Response(response) => response.status(),
            Outcome::Refused(refusal) => refusal.status(),
            #[cfg(feature = "problem")]
            Outcome::Problem(problem) => {
                StatusCode::from_u16(problem.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
            }
        };
        let failed = status.is_client_error() || status.is_server_error();
        let given = status.is_success()
            || status.is_redirection()
            || (failed && self.again.as_ref().is_some_and(|again| again(status)));
        let response = written_as(answered, writing).filter(|_| given);
        if let Some(response) = response {
            if self.keeps(&response, carried) {
                Done::Answered(written(&response))
            } else {
                Done::Unkept
            }
        } else if status.is_client_error() || (self.rolls_back && status.is_server_error()) {
            Done::Undone
        } else {
            Done::Unsettled
        }
    }

    /// What became of work that panicked, and was `answered` so: nobody can tell, or,
    /// where its key is freed, that it broke off, and its answer for whoever waits.
    fn broke(
        &self,
        answered: &Answered,
        carried: Option<&Carried>,
        writing: Option<&Writing>,
    ) -> Done {
        if !self.frees {
            return Done::Unsettled;
        }
        let response = written_as(answered, writing);
        let response = response.filter(|response| self.keeps(response, carried));
        Done::Broke(
            response
                .map(|response| written(&response))
                .unwrap_or_default(),
        )
    }

    /// Whether `response` may be kept to be given twice.
    fn keeps(&self, response: &Response, carried: Option<&Carried>) -> bool {
        let headers = response.headers();
        // A `Cache-Control` that cannot be read may say `no-store`.
        let shown_once = headers.contains_key(CACHE_CONTROL)
            && cache_control(headers).is_none_or(|said| said.holds("no-store"));
        (self.keeps_no_store || !shown_once) && !carried.is_some_and(Carried::has_nonce)
    }
}

/// The response `answered` is, or is written as by `writing`: none of a refusal and a
/// problem where that is not known.
fn written_as<'a>(answered: &'a Answered, writing: Option<&Writing>) -> Option<Cow<'a, Response>> {
    match (&answered.0, writing) {
        (Outcome::Response(response), _) => Some(Cow::Borrowed(response)),
        (_, None) => None,
        (Outcome::Refused(refusal), Some(writing)) => Some(Cow::Owned(writing.refusal(refusal))),
        #[cfg(feature = "problem")]
        (Outcome::Problem(problem), Some(writing)) => Some(Cow::Owned(writing.problem(problem))),
    }
}

/// What a request is asked of the store by.
struct Asked {
    /// Who sent it.
    caller: String,
    /// The key it names.
    key: IdempotencyKey,
    /// What tells it from another, where the application says so itself.
    request: Option<Vec<Vec<u8>>>,
    /// What its key is held to, where that is its caller's own.
    bounds: Option<OnceBounds>,
    /// Whether work that broke off frees its key.
    frees: bool,
}

/// What an attempt at a request's work came to: its answer, or what became of the
/// first of its key, with the request handed back.
type Came = Result<Answered, Box<(Begun, Incoming)>>;

/// How the pipeline will write what a request is refused, for it to be kept so.
struct Writing {
    forms: Forms,
    reader: Option<Reading>,
    /// The request, where the application writes its own refusals.
    head: Option<Parts>,
}

impl Writing {
    /// How a refusal of the request of `parts` is written.
    fn of(parts: &Parts) -> Option<Self> {
        let forms = parts.extensions.get::<Forms>().cloned();
        forms.map(|forms| Self {
            reader: Reading::of(parts),
            head: forms.writer.as_ref().map(|_| parts.clone()),
            forms,
        })
    }

    /// Who reads it, where that is known.
    fn reader(&self) -> Option<&dyn Reader> {
        self.reader.as_ref().map(|reading| &*reading.0)
    }

    /// The response `refusal` is written as.
    fn refusal(&self, refusal: &Refusal) -> Response {
        let (reader, head) = (self.reader(), self.head.as_ref());
        self.forms.refusal(refusal, reader, head).0
    }

    /// The response `problem` is written as.
    #[cfg(feature = "problem")]
    fn problem(&self, problem: &Problem) -> Response {
        self.forms.problem(problem, self.reader()).0
    }
}

/// `response` as bytes: its status, each header that is kept as its name, a
/// `:` and its value, a line each, an empty line, and its body. No name holds
/// a `:` and no value a line feed.
fn written(response: &Response) -> Vec<u8> {
    let mut bytes = response.status().as_str().as_bytes().to_vec();
    for (name, value) in response.headers() {
        if !LEFT_OUT.contains(&name.as_str()) && !value.is_sensitive() {
            bytes.push(b'\n');
            bytes.extend(name.as_str().as_bytes());
            bytes.push(b':');
            bytes.extend(value.as_bytes());
        }
    }
    bytes.extend(b"\n\n");
    bytes.extend(response.body());
    bytes
}

/// The response `bytes` are, or `None` where they are not one [`written`]
/// here.
fn read(bytes: &[u8]) -> Option<Response> {
    let end = bytes.windows(2).position(|pair| pair == b"\n\n")?;
    let (head, body) = bytes.split_at(end);
    let mut lines = head.split(|byte| *byte == b'\n');
    let status = StatusCode::from_bytes(lines.next()?).ok()?;
    let mut response = Response::new(body.get(2..)?.to_vec());
    #[cfg(feature = "compression")]
    left_plain(&mut response);
    *response.status_mut() = status;
    for line in lines {
        let colon = line.iter().position(|byte| *byte == b':')?;
        let (name, value) = line.split_at(colon);
        let name = HeaderName::from_bytes(name).ok()?;
        let value = HeaderValue::from_bytes(value.get(1..)?).ok()?;
        response.headers_mut().append(name, value);
    }
    Some(response)
}

/// The answer to a request that is not the first of its key, whose first
/// came to `told`.
fn again(told: Begun) -> Answered {
    let (said, refused) = match told {
        Begun::Answered(said) => (said, IdempotencyRefused::Unkept),
        Begun::Broke(said) => (said, IdempotencyRefused::Broken),
        Begun::Busy { wait, .. } => return IdempotencyRefused::Busy { wait }.answer(),
        Begun::Other => return IdempotencyRefused::Reused.answer(),
        Begun::Full => return IdempotencyRefused::Full.answer(),
        Begun::Unkept => return IdempotencyRefused::Unkept.answer(),
        Begun::First(_) | Begun::Unsettled => return IdempotencyRefused::Unsettled.answer(),
    };
    read(&said).map_or_else(|| refused.answer(), Answer::answer)
}

/// Why [`Idempotent`] refused a request, which the application's refusal is
/// made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IdempotencyRefused {
    /// It names no key: `400`.
    Missing,
    /// Its key cannot be read, or it names more than one: `400`.
    Unread,
    /// Nobody was found to have sent it, so its key is nobody's: `403`.
    Callerless,
    /// Its key was used for another request: `422`.
    Reused,
    /// The first of its key is under way: `409`.
    Busy {
        /// How long until it is no longer thought to be.
        wait: Duration,
    },
    /// The first of its key was begun, and what became of it is not known:
    /// `409`.
    Unsettled,
    /// The first of its key was carried out, and its answer is not given
    /// again: `409`.
    Unkept,
    /// The first of its key, which it waited for, broke off before it was answered, and
    /// the next that is sent is carried out: `409`.
    Broken,
    /// Whoever sent it holds as many keys as
    /// [`OnceBounds::attempts`] lets it, and none that may be forgotten: `429`.
    Full,
    /// The store did not say whether its key was used: `503`.
    Unavailable,
}

impl IdempotencyRefused {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Missing => "idempotency_key_missing",
            Self::Unread => "idempotency_key_unread",
            Self::Callerless => "idempotency_key_callerless",
            Self::Reused => "idempotency_key_reused",
            Self::Busy { .. } => "idempotency_key_busy",
            Self::Unsettled => "idempotency_key_unsettled",
            Self::Unkept => "idempotency_key_unkept",
            Self::Broken => "idempotency_key_broken",
            Self::Full => "idempotency_key_full",
            Self::Unavailable => "idempotency_key_unavailable",
        }
    }

    /// The status it is answered with.
    #[must_use]
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Missing | Self::Unread => StatusCode::BAD_REQUEST,
            Self::Callerless => StatusCode::FORBIDDEN,
            Self::Reused => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Busy { .. } | Self::Unsettled | Self::Unkept | Self::Broken => {
                StatusCode::CONFLICT
            }
            Self::Full => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// What happened, what it means and what to do.
    const fn sentences(self) -> [Sentence<'static>; 3] {
        match self {
            Self::Missing => [
                messages::feature_idempotency_missing_what(),
                messages::feature_idempotency_missing_means(),
                messages::feature_idempotency_missing_todo(),
            ],
            Self::Unread => [
                messages::feature_idempotency_unread_what(),
                messages::nothing_done(),
                messages::feature_idempotency_unread_todo(),
            ],
            Self::Callerless => [
                messages::feature_idempotency_callerless_what(),
                messages::feature_idempotency_callerless_means(),
                messages::feature_idempotency_callerless_todo(),
            ],
            Self::Reused => [
                messages::feature_idempotency_reused_what(),
                messages::nothing_done(),
                messages::feature_idempotency_reused_todo(),
            ],
            Self::Busy { .. } => [
                messages::feature_idempotency_busy_what(),
                messages::not_twice(),
                messages::feature_idempotency_busy_todo(),
            ],
            Self::Unsettled => [
                messages::feature_idempotency_unsettled_what(),
                messages::feature_idempotency_unsettled_means(),
                messages::feature_idempotency_unsettled_todo(),
            ],
            Self::Unkept => [
                messages::feature_idempotency_unkept_what(),
                messages::not_twice(),
                messages::feature_idempotency_unkept_todo(),
            ],
            Self::Broken => [
                messages::feature_idempotency_broken_what(),
                messages::feature_idempotency_broken_means(),
                messages::feature_idempotency_broken_todo(),
            ],
            Self::Full => [
                messages::feature_idempotency_full_what(),
                messages::nothing_done(),
                messages::feature_idempotency_full_todo(),
            ],
            Self::Unavailable => [
                messages::feature_idempotency_unavailable_what(),
                messages::nothing_done(),
                messages::feature_idempotency_unavailable_todo(),
            ],
        }
    }

    /// What was refused, as a sentence.
    const fn message(self) -> Sentence<'static> {
        match self {
            Self::Missing => messages::feature_idempotency_missing_detail(),
            Self::Unread => messages::feature_idempotency_unread_detail(),
            Self::Callerless => messages::feature_idempotency_callerless_detail(),
            Self::Reused => messages::feature_idempotency_reused_detail(),
            Self::Busy { .. } => messages::feature_idempotency_busy_detail(),
            Self::Unsettled => messages::feature_idempotency_unsettled_detail(),
            Self::Unkept => messages::feature_idempotency_unkept_detail(),
            Self::Broken => messages::feature_idempotency_broken_detail(),
            Self::Full => messages::feature_idempotency_full_detail(),
            Self::Unavailable => messages::feature_idempotency_unavailable_detail(),
        }
    }
}

lunarlight_said::says!(IdempotencyRefused);

impl std::error::Error for IdempotencyRefused {}

impl From<IdempotencyRefused> for Refusal {
    fn from(refused: IdempotencyRefused) -> Self {
        let feature = FeatureRefusal::new(refused, refused.kind(), refused.status());
        let feature = feature.saying(refused.message(), refused.sentences());
        let IdempotencyRefused::Busy { wait } = refused else {
            return feature.into();
        };
        let wait = HeaderValue::from(whole_seconds(wait));
        feature.header(RETRY_AFTER, wait).into()
    }
}

/// Answered as the refusal it is.
impl Answer for IdempotencyRefused {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests;
