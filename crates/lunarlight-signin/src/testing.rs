//! What the tests of every module build from: the store, the clock and
//! the random bytes they are handed, and the requests a browser sends.

use std::future::{Future, ready};
use std::ops::Deref;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use http::header::{COOKIE, HeaderName};
use http::{HeaderMap, HeaderValue};
use jiff::Timestamp;
use lunarlight_crypto::SharedKey;
use lunarlight_http::SetCookie;
use lunarlight_secret::Secret;
use lunarlight_store::{Kv, Pair, StoreError};
use lunarlight_testkit::{
    FakeKv, FakeRandom, KvCall, MeddledKv, StoppedClock, answered as polled, sendable,
};

use crate::PREFIX;
use crate::account::AccountsError;
use crate::contacts::{Contact, Contacts};
use crate::notice::{Notice, Notices, NoticesError};
use crate::outbox::Outbox;
use crate::proven::Proven;
use crate::refused::SignInError;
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

/// A store over the one a test holds, which the test meddles with.
pub(crate) type Meddled<'k> = MeddledKv<'k, &'k FakeKv>;

/// The store `kv`, answering the first `pass` writes and removals of a record
/// of `kind`, and no more.
pub(crate) fn failing_kv<'k>(kv: &'k FakeKv, kind: &str, pass: usize) -> Meddled<'k> {
    MeddledKv::over(kv).failing_writes(&[PREFIX, kind], pass)
}

/// The store `kv`, beside which another request writes a record of `kind`
/// again each of the first `times` times one is read.
pub(crate) fn crowded_kv<'k>(kv: &'k FakeKv, kind: &str, times: usize) -> Meddled<'k> {
    MeddledKv::over(kv).crowded(&[PREFIX, kind], times)
}

/// The store of `held`, in which `meanwhile` is done just before a record of
/// `kind` is first written or removed.
fn between<'p>(
    held: &'p Ports,
    kind: &'static str,
    meanwhile: impl Fn() -> Result<(), SignInError> + Send + Sync + 'p,
) -> Meddled<'p> {
    let done = AtomicBool::new(false);
    MeddledKv::over(&*held.kv).before(move |_, call, key| {
        let of_kind = key.get(1).is_some_and(|one| one == kind);
        if call.writes() && of_kind && !done.swap(true, SeqCst) {
            meanwhile().map_err(|_| StoreError::unavailable("down"))?;
        }
        Ok(())
    })
}

/// The store of `held`, in which the sessions of `subject` are ended just
/// before a record of `kind` is written or removed: a password reset while a
/// sign-in is judged.
pub(crate) fn resetting<'p>(
    held: &'p Ports,
    kind: &'static str,
    subject: &'static str,
) -> Meddled<'p> {
    between(held, kind, move || {
        run(Sessions::new().end_all(&*held.kv, &held.clock, subject))
    })
}

/// The store of `held`, in which somebody signs out of `session` just before a
/// record of `kind` is written or removed: a sign-out while another request of
/// the session is under way.
pub(crate) fn signing_out<'p>(
    held: &'p Ports,
    kind: &'static str,
    session: &'p Session,
) -> Meddled<'p> {
    between(held, kind, move || {
        run(Sessions::new().end(&*held.kv, session)).map(drop)
    })
}

/// The store `kv`, which keeps what it is asked.
pub(crate) fn counted_kv(kv: &FakeKv) -> Meddled<'_> {
    MeddledKv::over(kv)
}

/// Every call `kv` was asked, the first first, each with the kind of record it
/// was of.
pub(crate) fn kinds(kv: &Meddled<'_>) -> Vec<(KvCall, String)> {
    let kind = |key: Vec<String>| key.into_iter().nth(1).unwrap_or_default();
    let calls = kv.calls().into_iter();
    calls.map(|(call, key)| (call, kind(key))).collect()
}

/// What sends nothing and keeps every notice it is handed, in their
/// order, answering [`NoticesError`] where it was made to fail.
struct Kept {
    held: Mutex<Vec<Notice>>,
    failing: bool,
}

impl Notices for Kept {
    fn send(&self, notice: Notice) -> impl Future<Output = Result<(), NoticesError>> + Send {
        self.held.lock().unwrap().push(notice);
        ready(if self.failing {
            Err(NoticesError)
        } else {
            Ok(())
        })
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
    fn send(&self, notice: Notice) -> impl Future<Output = Result<(), NoticesError>> + Send {
        self.kept.send(notice)
    }
}

/// Whoever they are asked after, reached at the one address the test names,
/// at none, or not looked up at all.
pub(crate) struct Reached(pub(crate) Result<Option<&'static str>, AccountsError>);

impl Contacts for Reached {
    fn contact(
        &self,
        _: &str,
    ) -> impl Future<Output = Result<Option<Contact>, AccountsError>> + Send {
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
pub(crate) fn overtaken(held: &Ports, subject: &str) -> Result<Option<Session>, SignInError> {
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
pub(crate) fn loaded(held: &Ports, headers: &HeaderMap) -> Result<Option<Session>, SignInError> {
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
