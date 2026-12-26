//! A request that is sent twice and carried out once, by the
//! `Idempotency-Key` it names the attempt by, as the IETF's
//! draft-ietf-httpapi-idempotency-key-header-09 describes one.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use http::header::{CACHE_CONTROL, HeaderName, RETRY_AFTER};
use http::{HeaderMap, HeaderValue, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_http::idempotency::HEADER;
use lunarlight_http::{Headers, IdempotencyKey};
use lunarlight_port::Boxed;
use lunarlight_rand::Random;
use lunarlight_store::{Begun, Claim, Done, Kv, Once, StoreError};

use crate::answer::{Answer, Answered, Outcome, Response};
use crate::app::Erased;
use crate::carried::{Carried, cache_control};
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::handler::Answering;
use crate::incoming::Incoming;
use crate::keyed::Keyed;
#[cfg(feature = "compression")]
use crate::packed::left_plain;
use crate::refusal::{Refusal, whole_seconds};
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

/// Who a request is sent by, `None` where nobody is named, or the answer to
/// one that does not say.
type Caller = Box<dyn Fn(&Incoming) -> Result<Option<String>, Answered> + Send + Sync>;

/// A store's [`Once`] with its store, its clock and its source forgotten,
/// as a group keeps it.
trait Repeating: Send + Sync {
    /// What asking for the work of `caller` and `key` came to.
    fn ask<'a>(
        &'a self,
        caller: &'a str,
        key: &'a str,
        request: &'a [&'a [u8]],
    ) -> Boxed<'a, Result<Begun, StoreError>>;

    /// Says what became of the work of `claim`.
    fn say(&self, claim: Claim, done: Done) -> Boxed<'_, Result<bool, StoreError>>;
}

impl<K: Kv + Send, C: Clock + Send, R: Random + Send> Repeating for Once<K, C, R> {
    fn ask<'a>(
        &'a self,
        caller: &'a str,
        key: &'a str,
        request: &'a [&'a [u8]],
    ) -> Boxed<'a, Result<Begun, StoreError>> {
        Box::pin(self.begin(caller, key, request))
    }

    fn say(&self, claim: Claim, done: Done) -> Boxed<'_, Result<bool, StoreError>> {
        Box::pin(self.settle(claim, done))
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
///   the byte.
/// - One whose first is still under way is `409`, with a `Retry-After`.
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
/// told otherwise. Left out are its cookies, any header marked sensitive,
/// and what says of the connection. Security headers, limits and a request's
/// id are each answer's own.
///
/// What is kept is the plain answer, whether or not the first was packed for
/// its client, and one given again is never packed: what its handler said of
/// the secrets it holds is not kept beside it.
///
/// An answer that is not to be given twice is not kept, and whoever asks
/// again learns that the work was done: one longer than the [`Once`] keeps,
/// one whose handler wrote `Cache-Control: no-store` or one that cannot be
/// read, and one with a `Nonce`. A handler whose answer holds a secret shown
/// once writes `no-store`.
///
/// The answers are in the store as they were sent, so a store others read
/// is wrapped in `lunarlight-store`'s `Sealed`.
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
///   to say what was done.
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
/// use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom};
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
/// let once = Once::new(FakeKv::default(), FakeClock::default(), FakeRandom::seeded(1), keys);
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
}

/// What it lets past and frees: the store and whom it finds a caller by
/// show as nothing.
impl fmt::Debug for Idempotent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Idempotent")
            .field("optional", &self.optional)
            .field("rolls_back", &self.rolls_back)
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
        (self.wired)()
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
            Answering::new(async move {
                let run = |incoming: Incoming| handler(incoming, &context);
                idempotent.answered(incoming, run).await
            })
        })
    }

    /// The answer to `incoming`: what `run` makes of it, where it is the
    /// first of its key, and what became of the first where it is not.
    async fn answered(
        &self,
        incoming: Incoming,
        run: impl FnOnce(Incoming) -> Answering + Send,
    ) -> Answered {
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
        let logger = incoming.logger().clone();
        let claim = match self.begun(&incoming, &caller, &key).await {
            Ok(Begun::First(claim)) => claim,
            Ok(told) => return again(told),
            Err(error) => {
                logger.warning(&format!(
                    "an idempotency key could not be looked up: {error}"
                ));
                return IdempotencyRefused::Unavailable.answer();
            }
        };
        let carried = Carried::of(incoming.parts()).cloned();
        let answered = run(incoming).await;
        let done = self.done(&answered, carried.as_ref());
        match self.once.say(claim, done).await {
            Ok(true) => {}
            Ok(false) => logger.warning(
                "an idempotency key ended before its request was answered, so it may be carried out again",
            ),
            Err(error) => logger.warning(&format!(
                "what became of an idempotency key was not kept, so it is held until it ends: {error}"
            )),
        }
        answered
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

    /// What asking the store for the work of `incoming` came to, which
    /// `caller` names by `key`.
    async fn begun(
        &self,
        incoming: &Incoming,
        caller: &str,
        key: &IdempotencyKey,
    ) -> Result<Begun, StoreError> {
        let uri = incoming.uri();
        // A query that is empty is not one that is not there.
        let query = uri.query().map(|query| format!("?{query}"));
        let request = [
            incoming.method().as_str().as_bytes(),
            uri.path().as_bytes(),
            query.as_deref().unwrap_or_default().as_bytes(),
            incoming.body(),
        ];
        self.once.ask(caller, key.as_str(), &request).await
    }

    /// What `answered` says became of the work.
    fn done(&self, answered: &Answered, carried: Option<&Carried>) -> Done {
        let status = match &answered.0 {
            Outcome::Response(response) => {
                let status = response.status();
                if status.is_success() || status.is_redirection() {
                    return kept(response, carried);
                }
                status
            }
            Outcome::Refused(refusal) => refusal.status(),
            #[cfg(feature = "problem")]
            Outcome::Problem(problem) => {
                StatusCode::from_u16(problem.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
            }
        };
        if status.is_client_error() || (self.rolls_back && status.is_server_error()) {
            Done::Undone
        } else {
            Done::Unsettled
        }
    }
}

/// `response` as it is kept, or that it is not to be given twice.
fn kept(response: &Response, carried: Option<&Carried>) -> Done {
    let headers = response.headers();
    // A `Cache-Control` that cannot be read may say `no-store`.
    let unkept = headers.contains_key(CACHE_CONTROL)
        && cache_control(headers).is_none_or(|said| said.holds("no-store"));
    if unkept || carried.is_some_and(Carried::has_nonce) {
        Done::Unkept
    } else {
        Done::Answered(written(response))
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
    let refused = match told {
        Begun::Answered(bytes) => match read(&bytes) {
            Some(response) => return response.answer(),
            None => IdempotencyRefused::Unkept,
        },
        Begun::Busy { wait } => IdempotencyRefused::Busy { wait },
        Begun::Other => IdempotencyRefused::Reused,
        Begun::Unkept => IdempotencyRefused::Unkept,
        Begun::First(_) | Begun::Unsettled => IdempotencyRefused::Unsettled,
    };
    refused.answer()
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
            Self::Busy { .. } | Self::Unsettled | Self::Unkept => StatusCode::CONFLICT,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    /// What happened, what it means and what to do.
    const fn explanation(self) -> [&'static str; 3] {
        match self {
            Self::Missing => [
                "The request has no Idempotency-Key.",
                "Nothing was done: sent again, it could not be told from a second one.",
                "Send it with an Idempotency-Key of its own, such as a random UUID, and the same key each time it is sent again.",
            ],
            Self::Unread => [
                "The request's Idempotency-Key cannot be read.",
                "Nothing was done.",
                "Send one key, of at most 255 printable ASCII characters.",
            ],
            Self::Callerless => [
                "Nobody is known to have sent the request.",
                "Nothing was done: an Idempotency-Key belongs to whoever sends it.",
                "Sign in, and send it again.",
            ],
            Self::Reused => [
                "The Idempotency-Key was used for another request.",
                "Nothing was done.",
                "Send this request with a key of its own.",
            ],
            Self::Busy { .. } => [
                "A request with this Idempotency-Key is under way.",
                "It is not carried out a second time.",
                "Wait, and send the same request again to be given its answer.",
            ],
            Self::Unsettled => [
                "A request with this Idempotency-Key was begun, and what became of it is not known.",
                "It is not carried out a second time, as it may have been done.",
                "Find out whether it was done, and send it with a new key only where it was not.",
            ],
            Self::Unkept => [
                "A request with this Idempotency-Key was carried out, and its answer is not given again.",
                "It is not carried out a second time.",
                "Read what it made from where it is kept.",
            ],
            Self::Unavailable => [
                "Whether the Idempotency-Key was used could not be looked up.",
                "Nothing was done.",
                "Send the same request with the same key later.",
            ],
        }
    }
}

/// What was refused, as a sentence.
impl fmt::Display for IdempotencyRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "the request has no idempotency key",
            Self::Unread => "the request's idempotency key cannot be read",
            Self::Callerless => "nobody is known to have sent the request, so its key is nobody's",
            Self::Reused => "the idempotency key was used for another request",
            Self::Busy { .. } => "a request with this idempotency key is under way",
            Self::Unsettled => "what became of the request with this idempotency key is not known",
            Self::Unkept => "the answer to the request with this idempotency key was not kept",
            Self::Unavailable => "the idempotency key could not be looked up",
        })
    }
}

impl std::error::Error for IdempotencyRefused {}

impl From<IdempotencyRefused> for Refusal {
    fn from(refused: IdempotencyRefused) -> Self {
        let [what, means, todo] = refused.explanation();
        let feature = FeatureRefusal::new(refused, refused.kind(), refused.status());
        let feature = feature.explained(what, means, todo);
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
