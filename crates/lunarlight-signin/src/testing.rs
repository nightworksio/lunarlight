//! What the tests of every module build from: the store, the clock and
//! the random bytes they are handed, and the requests a browser sends.

use std::future::{Future, ready};
use std::ops::Deref;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use http::header::{COOKIE, HeaderName};
use http::{HeaderMap, HeaderValue};
use jiff::Timestamp;
use lunarlight_crypto::SharedKey;
use lunarlight_http::SetCookie;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered as polled, sendable};

use crate::account::Unkept;
use crate::contacts::{Contact, Contacts};
use crate::notice::{Notice, Notices, Unsent};
use crate::outbox::Outbox;
use crate::proven::Proven;
use crate::refused::SignInRefusal;
use crate::session::{Session, Sessions};

/// The key the tests' bearer tokens are signed with.
pub(crate) fn key() -> SharedKey {
    SharedKey::new(Secret::named("API_KEY", vec![7; 32])).unwrap()
}

/// A key a cookie or a secret is sealed under, each byte `byte`.
pub(crate) fn shared(byte: u8) -> SharedKey {
    SharedKey::new(Secret::new(vec![byte; 32])).unwrap()
}

/// The second every test starts at.
pub(crate) const NOW: i64 = 1_800_000_000;

/// The ports a test hands what it tests: a store in memory, a clock that
/// stands at [`NOW`] until a test moves it, and random bytes without end.
pub(crate) struct Ports {
    pub(crate) kv: Arc<FakeKv>,
    pub(crate) clock: StoppedClock,
    pub(crate) random: FakeRandom,
}

impl Ports {
    /// The ports, the random bytes drawn from `seed`.
    pub(crate) fn seeded(seed: u64) -> Self {
        Self {
            kv: Arc::default(),
            clock: StoppedClock::at(Timestamp::from_second(NOW).unwrap()),
            random: FakeRandom::seeded(seed),
        }
    }

    /// The clock moved on by `seconds`.
    pub(crate) fn later(&self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds));
    }
}

/// A store that keeps what the store it wraps keeps, and does not answer
/// a write or a removal of one kind of record once it has answered `pass`
/// of them.
pub(crate) struct Failing<'k> {
    kv: &'k FakeKv,
    kind: &'static str,
    pass: AtomicUsize,
}

impl<'k> Failing<'k> {
    /// The store, answering the first `pass` writes and removals of `kind`.
    pub(crate) fn after(kv: &'k FakeKv, kind: &'static str, pass: usize) -> Self {
        Self {
            kv,
            kind,
            pass: AtomicUsize::new(pass),
        }
    }

    /// One more write or removal of what is at `key`, where it is answered.
    fn spend(&self, key: &[String]) -> Result<(), StoreError> {
        let spend = |left: usize| left.checked_sub(1);
        let of_kind = key.get(1).is_some_and(|kind| kind == self.kind);
        if of_kind && self.pass.try_update(SeqCst, SeqCst, spend).is_err() {
            return Err(StoreError::unavailable("down"));
        }
        Ok(())
    }
}

impl Current for Failing<'_> {}

impl Kv for Failing<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.kv.get(key)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.spend(key)?;
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.spend(key)?;
        self.kv.delete_if(key, expected).await
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}

/// A store that keeps what the store it wraps keeps, beside which another
/// request writes a record of one kind again each of the first `left` times
/// it is read.
pub(crate) struct Crowded<'k> {
    kv: &'k FakeKv,
    kind: &'static str,
    left: AtomicUsize,
}

impl<'k> Crowded<'k> {
    /// The store, whose records of `kind` are written again `left` times.
    pub(crate) fn of(kv: &'k FakeKv, kind: &'static str, left: usize) -> Self {
        Self {
            kv,
            kind,
            left: AtomicUsize::new(left),
        }
    }
}

impl Current for Crowded<'_> {}

impl Kv for Crowded<'_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        let read = self.kv.get(key).await?;
        let of_kind = key.get(1).is_some_and(|kind| kind == self.kind);
        let spend = |left: usize| left.checked_sub(1);
        if let Some(stamped) = &read
            && of_kind
            && self.left.try_update(SeqCst, SeqCst, spend).is_ok()
        {
            let stamp = Some(stamped.versionstamp.clone());
            self.kv.set_if(key, stamped.value.clone(), stamp).await?;
        }
        Ok(read)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.kv.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}

/// What somebody else does while a request is under way.
enum Meanwhile<'p> {
    /// Resets the password of a subject, whose sessions are all ended.
    Resets(&'static str),
    /// Signs out of a session.
    SignsOut(&'p Session),
}

/// A store that keeps what the store it wraps keeps, in which somebody else
/// ends sessions just before a record of one kind is first written or
/// removed: a password reset while a sign-in is judged, or a sign-out while
/// another request of the session is under way.
pub(crate) struct Between<'p> {
    held: &'p Ports,
    kind: &'static str,
    meanwhile: Meanwhile<'p>,
    done: AtomicBool,
}

impl<'p> Between<'p> {
    /// The store of `held`, in which the sessions of `subject` are ended
    /// before a record of `kind` is written or removed.
    pub(crate) fn writing(held: &'p Ports, kind: &'static str, subject: &'static str) -> Self {
        Self {
            held,
            kind,
            meanwhile: Meanwhile::Resets(subject),
            done: AtomicBool::new(false),
        }
    }

    /// The store of `held`, in which somebody signs out of `session` before a
    /// record of `kind` is written or removed.
    pub(crate) fn signing_out(held: &'p Ports, kind: &'static str, session: &'p Session) -> Self {
        Self {
            held,
            kind,
            meanwhile: Meanwhile::SignsOut(session),
            done: AtomicBool::new(false),
        }
    }

    /// The sessions ended, where `key` is the first of its kind that is
    /// written or removed.
    async fn reached(&self, key: &[String]) -> Result<(), StoreError> {
        let of_kind = key.get(1).is_some_and(|kind| kind == self.kind);
        if of_kind && !self.done.swap(true, SeqCst) {
            let Ports { kv, clock, .. } = self.held;
            let sessions = Sessions::new();
            let ended = match self.meanwhile {
                Meanwhile::Resets(subject) => sessions.end_all(&**kv, clock, subject).await,
                Meanwhile::SignsOut(session) => sessions.end(&**kv, session).await.map(|_| ()),
            };
            ended.map_err(|_| StoreError::unavailable("down"))?;
        }
        Ok(())
    }
}

impl Current for Between<'_> {}

impl Kv for Between<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.held.kv.get(key)
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.reached(key).await?;
        self.held.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.reached(key).await?;
        self.held.kv.delete_if(key, expected).await
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.held.kv.list(prefix)
    }
}

/// A store that keeps what the store it wraps keeps, and what it was asked
/// for: each call, by its name and the kind of record it was of.
pub(crate) struct Counting<'k> {
    kv: &'k FakeKv,
    calls: Mutex<Vec<(&'static str, String)>>,
}

impl<'k> Counting<'k> {
    /// The store over `kv`, asked for nothing.
    pub(crate) fn over(kv: &'k FakeKv) -> Self {
        Self {
            kv,
            calls: Mutex::default(),
        }
    }

    /// Every call it was asked, the first first.
    pub(crate) fn calls(&self) -> Vec<(&'static str, String)> {
        self.calls.lock().unwrap().clone()
    }

    /// Keeps that `call` was asked of the record at `key`.
    fn asked(&self, call: &'static str, key: &[String]) {
        let kind = key.get(1).cloned().unwrap_or_default();
        self.calls.lock().unwrap().push((call, kind));
    }
}

impl Current for Counting<'_> {}

impl Kv for Counting<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.asked("get", key);
        self.kv.get(key)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        self.asked("set_if", key);
        self.kv.set_if(key, value, expected)
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.asked("delete_if", key);
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.asked("list", prefix);
        self.kv.list(prefix)
    }
}

/// What sends nothing and keeps every notice it is handed, in their
/// order, answering [`Unsent`] where it was made to fail.
struct Kept {
    held: Mutex<Vec<Notice>>,
    failing: bool,
}

impl Notices for Kept {
    fn send(&self, notice: Notice) -> impl Future<Output = Result<(), Unsent>> + Send {
        self.held.lock().unwrap().push(notice);
        ready(if self.failing { Err(Unsent) } else { Ok(()) })
    }
}

/// An outbox over a [`Kept`], sent as the test asks what was sent.
pub(crate) struct Recorded {
    kept: Arc<Kept>,
    outbox: Outbox,
}

impl Recorded {
    /// One that sends.
    pub(crate) fn new() -> Self {
        Self::over(false)
    }

    /// One whose every notice is not sent.
    pub(crate) fn failing() -> Self {
        Self::over(true)
    }

    fn over(failing: bool) -> Self {
        let kept = Arc::new(Kept {
            held: Mutex::default(),
            failing,
        });
        let outbox = Outbox::new(Arc::clone(&kept), |_| {});
        Self { kept, outbox }
    }

    /// What was sent, once everything that waited is.
    fn emptied(&self) -> MutexGuard<'_, Vec<Notice>> {
        if let Some(work) = self.outbox.finish() {
            run(work);
        }
        self.kept.held.lock().unwrap()
    }

    /// Every notice it was handed and holds, the first first.
    pub(crate) fn sent(&self) -> Vec<Notice> {
        self.emptied().clone()
    }

    /// The notice it was handed last, taken from what it holds.
    pub(crate) fn last(&self) -> Option<Notice> {
        self.emptied().pop()
    }
}

/// Handed to what asks for an outbox as the one it holds.
impl Deref for Recorded {
    type Target = Outbox;

    fn deref(&self) -> &Outbox {
        &self.outbox
    }
}

impl Notices for Recorded {
    fn send(&self, notice: Notice) -> impl Future<Output = Result<(), Unsent>> + Send {
        self.kept.send(notice)
    }
}

/// Whoever they are asked after, reached at the one address the test names,
/// at none, or not looked up at all.
pub(crate) struct Reached(pub(crate) Result<Option<&'static str>, Unkept>);

impl Contacts for Reached {
    fn contact(&self, _: &str) -> impl Future<Output = Result<Option<Contact>, Unkept>> + Send {
        ready(self.0.map(|address| address.map(Contact::from)))
    }
}

/// `subject`, who proved who they are to `sessions` just now.
pub(crate) fn proven(held: &Ports, sessions: &Sessions, subject: &str) -> Proven {
    run(sessions.proving(&*held.kv, subject)).unwrap().held()
}

/// A session of `subject`, signed in to at [`NOW`].
pub(crate) fn session(subject: &str) -> Session {
    begun(&Ports::seeded(9), subject)
}

/// A session of `subject` begun in the store of `held`, in a browser that
/// carried none.
pub(crate) fn begun(held: &Ports, subject: &str) -> Session {
    let (sessions, none) = (Sessions::new(), HeaderMap::new());
    let proven = proven(held, &sessions, subject);
    let started = sessions.start(&*held.kv, &held.random, &held.clock, &none, &proven);
    run(started).unwrap().session().clone()
}

/// What the store holds of a session begun for `subject`, whose sessions
/// were all ended between what was judged of them and its beginning.
pub(crate) fn overtaken(held: &Ports, subject: &str) -> Result<Option<Session>, SignInRefusal> {
    let (sessions, none) = (Sessions::new(), HeaderMap::new());
    let proven = proven(held, &sessions, subject);
    run(sessions.end_all(&*held.kv, &held.clock, subject)).unwrap();
    let begun = sessions.start(&*held.kv, &held.random, &held.clock, &none, &proven);
    loaded(held, &carrying(run(begun).unwrap().cookie()))
}

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
pub(crate) fn run<F: Future + Send>(future: F) -> F::Output {
    polled(sendable(future)).unwrap()
}

/// Every key the store holds below `prefix`.
pub(crate) fn keys(held: &Ports, prefix: &[&str]) -> Vec<Vec<String>> {
    let prefix: Vec<String> = prefix.iter().map(|part| (*part).to_owned()).collect();
    let pairs: Vec<Pair> = run(held.kv.list(&prefix)).unwrap();
    pairs.into_iter().map(|pair| pair.key).collect()
}

/// The session `headers` carry, as the store holds it.
pub(crate) fn loaded(held: &Ports, headers: &HeaderMap) -> Result<Option<Session>, SignInRefusal> {
    run(Sessions::new().load(&*held.kv, &held.clock, headers))
}

/// Headers of each `(name, value)` of `pairs`, in their order.
pub(crate) fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.append(
            HeaderName::from_bytes(name.as_bytes()).unwrap(),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    map
}

/// The headers of a browser that carries `cookie` back, as it was set.
pub(crate) fn carrying(cookie: &SetCookie) -> HeaderMap {
    let mut map = HeaderMap::new();
    let pair = format!("{}={}", cookie.name(), cookie.value().expose());
    map.insert(COOKIE, HeaderValue::from_str(&pair).unwrap());
    map
}

/// `cookie` as its `Set-Cookie` writes it, the value shown.
pub(crate) fn written(cookie: &SetCookie) -> String {
    cookie.header().expose().to_string()
}
