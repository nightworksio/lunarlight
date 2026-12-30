//! What the tests of every module build from: the store, the clock and
//! the random bytes they are handed, a session begun and a bearer token
//! made over them, and the requests an application answers.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use http::header::COOKIE;
use http::{HeaderMap, HeaderValue, Request};
use jiff::Timestamp;
use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth::{App, Response};
use lunarlight_secret::Secret;
use lunarlight_signin::{Bearers, Sessions, Started};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered, sendable};
use lunarlight_token::{Keys, Mint, Signing};

/// The second every test starts at.
pub(crate) const NOW: i64 = 1_800_000_000;

/// The key the tests' bearer tokens are signed with.
fn key() -> SharedKey {
    let bytes = Secret::new(vec![7; 32]);
    SharedKey::new(bytes).unwrap()
}

/// What signs and checks a token here.
pub(crate) fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(9))
}

/// Bearer tokens made for `purpose` under the test's key.
pub(crate) fn bearers(purpose: &str) -> Bearers {
    Bearers::new(Keys::new().hmac("api-1", key()).unwrap(), purpose)
}

/// The ports an application is handed: a store in memory it shares with
/// the test, a clock that stands at [`NOW`] until the test moves it, and
/// random bytes without end.
pub(crate) struct Ports {
    pub(crate) kv: Arc<FakeKv>,
    pub(crate) clock: StoppedClock,
    pub(crate) random: FakeRandom,
}

impl Ports {
    /// The ports, the random bytes drawn from `seed`.
    pub(crate) fn seeded(seed: u64) -> Self {
        let clock = StoppedClock::at(Timestamp::from_second(NOW).unwrap());
        let (kv, random) = (Arc::default(), FakeRandom::seeded(seed));
        Self { kv, clock, random }
    }

    /// The clock moved on by `seconds`.
    pub(crate) fn later(&self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds));
    }

    /// A session `sessions` begins for `subject`, in a browser that
    /// carried none.
    pub(crate) fn started(&self, sessions: &Sessions, subject: &str) -> Started {
        let browser = HeaderMap::new();
        let proven = run(sessions.proving(&*self.kv, subject)).unwrap().held();
        let started = sessions.start(&*self.kv, &self.random, &self.clock, &browser, &proven);
        run(started).unwrap()
    }

    /// The `Authorization` of a token for `api`, of `account-7`, lasting an
    /// hour, signed under the key `id`.
    pub(crate) fn authorized(&self, id: &str) -> String {
        let signing = Signing::hmac(id, key()).unwrap();
        let mint = Mint::new("api", Duration::from_hours(1)).subject("account-7");
        let crypto = crypto();
        let minted = run(signing.mint(&crypto, &self.random, &self.clock, &mint));
        format!("Bearer {}", minted.unwrap().token().expose())
    }
}

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
pub(crate) fn run<F: Future + Send>(future: F) -> F::Output {
    answered(sendable(future)).unwrap()
}

/// The headers of a request that carries `authorization`.
pub(crate) fn bearing(authorization: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let value = HeaderValue::from_str(authorization).unwrap();
    headers.insert(http::header::AUTHORIZATION, value);
    headers
}

/// The headers of a browser that carries the cookie of `started` back.
pub(crate) fn browser(started: &Started) -> HeaderMap {
    let cookie = started.cookie();
    let pair = [cookie.name(), cookie.value().expose().as_str()].join("=");
    HeaderMap::from_iter([(COOKIE, HeaderValue::try_from(pair).unwrap())])
}

/// A `GET` of `path` with `headers`.
pub(crate) fn getting(path: &str, headers: HeaderMap) -> Request<Vec<u8>> {
    let uri = format!("https://notes.example{path}");
    let mut request = Request::get(uri).body(Vec::new()).unwrap();
    *request.headers_mut() = headers;
    request
}

/// What `app` answers a `GET` of `path` with `headers`.
pub(crate) fn get(app: &App<()>, path: &str, headers: HeaderMap) -> Response {
    run(app.answer(getting(path, headers)))
}

/// The body of `response`, as text.
pub(crate) fn body(response: &Response) -> String {
    String::from_utf8(response.body().clone()).unwrap()
}
