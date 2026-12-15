//! What the tests of every module build from: the store, the clock and
//! the random bytes they are handed, and the requests a browser sends.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use http::header::{COOKIE, HeaderName};
use http::{HeaderMap, HeaderValue};
use jiff::Timestamp;
use lunarlight_crypto::SharedKey;
use lunarlight_http::SetCookie;
use lunarlight_moth::{Answer, App, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom, answered as polled, sendable};

/// The key the tests' bearer tokens are signed with.
pub(crate) fn key() -> SharedKey {
    SharedKey::new(Secret::named("API_KEY", vec![7; 32])).unwrap()
}

/// The second every test starts at.
pub(crate) const NOW: i64 = 1_800_000_000;

/// The ports a test hands what it tests: a store in memory, shared with
/// the application a test admits requests through, a clock that
/// stands at [`NOW`] until a test moves it, and random bytes without end.
pub(crate) struct Ports {
    pub(crate) kv: Arc<FakeKv>,
    pub(crate) clock: FakeClock,
    pub(crate) random: FakeRandom,
}

impl Ports {
    /// The ports, the random bytes drawn from `seed`.
    pub(crate) fn seeded(seed: u64) -> Self {
        Self {
            kv: Arc::default(),
            clock: FakeClock::at(Timestamp::from_second(NOW).unwrap()),
            random: FakeRandom::seeded(seed),
        }
    }

    /// The clock moved on by `seconds`.
    pub(crate) fn later(&self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds));
    }
}

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
pub(crate) fn run<F: Future + Send>(future: F) -> F::Output {
    polled(sendable(future)).unwrap()
}

/// The response `answer` is written as, by an application whose one
/// route answers with it.
pub(crate) fn answered<A>(answer: A) -> Response
where
    A: Answer + Clone + Send + Sync + 'static,
{
    let app = App::new(())
        .get("/", move || {
            let answer = answer.clone();
            async move { answer }
        })
        .unwrap();
    let request = http::Request::get("https://notes.example/")
        .body(Vec::<u8>::new())
        .unwrap();
    run(app.answer(request))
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
