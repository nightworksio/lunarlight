//! The limits the tests hold requests to, and what they ask of them.

use std::future::Future;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_store::{Kv, Limit, Limiter, Rate, Verdict, Window};
use lunarlight_testkit::{StoppedClock, answered};

pub const SECOND: Duration = Duration::from_secs(1);

/// What `future` answers: every store here answers at once.
pub fn done<F: Future>(future: F) -> F::Output {
    answered(future).unwrap()
}

/// When each test begins.
pub fn start() -> Timestamp {
    Timestamp::from_second(1_800_000_000).unwrap()
}

/// What the limits are kept under.
pub fn prefix() -> Vec<String> {
    vec!["limits".to_owned()]
}

/// Where the limit `name` keeps what it holds `subject` to.
pub fn key(name: &str, subject: &str) -> Vec<String> {
    vec!["limits".to_owned(), name.to_owned(), subject.to_owned()]
}

/// Two at once, then one a second.
pub fn pair() -> Limit {
    Limit::new("pair", Rate::every(SECOND).burst(2))
}

/// Five at once, then one a second.
pub fn five() -> Limit {
    Limit::new("five", Rate::every(SECOND).burst(5))
}

pub const MINUTE: Duration = Duration::from_secs(60);

/// Two in each minute.
pub fn minute() -> Limit {
    Limit::new("minute", Window::of(MINUTE).holds(2))
}

/// What `kv` holds at `key`.
pub fn kept<K: Kv>(kv: &K, key: &[String]) -> Option<String> {
    let stamped = done(kv.get(key)).unwrap()?;
    Some(String::from_utf8(stamped.value).unwrap())
}

/// What `limiter` makes of a request of one to `chain`.
pub fn admit<K: Kv>(limiter: &Limiter<K, &StoppedClock>, chain: &[(&Limit, &str)]) -> Verdict {
    done(limiter.admit(chain, 1)).unwrap()
}
