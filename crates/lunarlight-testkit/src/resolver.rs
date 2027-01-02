//! Names that stand for what a test says.

use std::collections::{BTreeMap, VecDeque};
use std::net::IpAddr;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};
use lunarlight_egress::{Resolver, ResolverError};

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::held::Held;
use crate::when::When;

/// A [`Resolver`] of the names a test gave it. Any other stands for nothing.
///
/// It is a [`Timer`] and a [`Clock`] as well, as a resolver of a host is,
/// which a policy's connections are timed by: on the timer it was given
/// with [`timing`](Self::timing) and that timer's clock, or never on a
/// clock that stands still, so a connection waits as long as whatever it
/// waits for and a lookup takes no time.
#[derive(Debug, Default)]
pub struct FakeResolver(Held<Names>);

type Looked = Result<Vec<IpAddr>, ResolverError>;

#[derive(Default)]
struct Names {
    answers: BTreeMap<String, VecDeque<(Looked, When)>>,
    asked: Vec<String>,
    timer: Option<StoppedTimer>,
}

impl FakeResolver {
    /// The resolver, where `host` stands for `addresses`.
    ///
    /// A host that is given more than once stands for each in turn, and for the
    /// last from then on: what a name does that passes a check and then leads
    /// somewhere else.
    #[must_use]
    pub fn with<A: Into<IpAddr>>(self, host: &str, addresses: impl IntoIterator<Item = A>) -> Self {
        self.answering(host, Ok(addresses.into_iter().map(Into::into).collect()))
    }

    /// The resolver, where `host` cannot be looked up, for the reason `why`. It
    /// takes its turn as an answer does.
    #[must_use]
    pub fn failing(self, host: &str, why: &str) -> Self {
        self.answering(host, Err(ResolverError::new(why)))
    }

    /// The resolver, where `host` stands for `addresses` once `timer` has
    /// waited `after`. It takes its turn as an answer does.
    #[must_use]
    pub fn late<A: Into<IpAddr>>(
        self,
        host: &str,
        addresses: impl IntoIterator<Item = A>,
        after: Duration,
        timer: &StoppedTimer,
    ) -> Self {
        let addresses = addresses.into_iter().map(Into::into).collect();
        self.answering_when(host, Ok(addresses), When::After(after, timer.clone()))
    }

    /// The resolver, where looking `host` up never ends: a name server that
    /// says nothing. It takes its turn as an answer does, so a host given
    /// nothing after it is never looked up again.
    #[must_use]
    pub fn silent(self, host: &str) -> Self {
        self.answering_when(host, Ok(Vec::new()), When::Never)
    }

    fn answering(self, host: &str, answer: Looked) -> Self {
        self.answering_when(host, answer, When::Now)
    }

    fn answering_when(self, host: &str, answer: Looked, when: When) -> Self {
        let host = host.to_ascii_lowercase();
        self.0
            .lock()
            .answers
            .entry(host)
            .or_default()
            .push_back((answer, when));
        self
    }

    /// The resolver, waiting on `timer` where it is asked to wait.
    #[must_use]
    pub fn timing(self, timer: &StoppedTimer) -> Self {
        self.0.lock().timer = Some(timer.clone());
        self
    }

    /// Every name it was asked for, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.0.lock().asked.clone()
    }

    fn answer(&self, host: &str) -> (Looked, When) {
        let mut names = self.0.lock();
        names.asked.push(host.to_owned());
        // A name carries no case.
        let answers = names.answers.get_mut(&host.to_ascii_lowercase());
        let answer = answers.and_then(|answers| {
            let answer = answers.pop_front()?;
            if answers.is_empty() {
                answers.push_back(answer.clone());
            }
            Some(answer)
        });
        answer.unwrap_or_else(|| (Ok(Vec::new()), When::Now))
    }
}

impl Resolver for FakeResolver {
    async fn addresses(&self, host: &str) -> Looked {
        let (answer, when) = awaited(|| self.answer(host)).await;
        when.come().await;
        answer
    }
}

impl Clock for FakeResolver {
    fn now(&self) -> Timestamp {
        let timer = self.0.lock().timer.clone();
        timer.map_or(Timestamp::UNIX_EPOCH, |timer| timer.clock().now())
    }
}

impl Timer for FakeResolver {
    async fn sleep(&self, duration: Duration) {
        let timer = self.0.lock().timer.clone();
        let when = timer.map_or(When::Never, |timer| When::After(duration, timer));
        when.come().await;
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::Poll;

    use super::*;
    use crate::StoppedClock;
    use crate::testing::finished;
    use lunarlight_port::poll_once;

    #[test]
    fn a_name_stands_for_what_it_was_given_and_any_other_for_nothing() {
        let resolver =
            FakeResolver::default().with("api.example", [[192, 0, 2, 1], [192, 0, 2, 2]]);
        let both = vec![[192, 0, 2, 1].into(), [192, 0, 2, 2].into()];
        assert_eq!(finished(resolver.addresses("API.example")), Ok(both));
        assert_eq!(finished(resolver.addresses("other.example")), Ok(vec![]));
        assert_eq!(resolver.asked(), ["API.example", "other.example"]);
    }

    #[test]
    fn a_name_that_moves_stays_where_it_moved_to() {
        let resolver = FakeResolver::default()
            .with("Api.example", [[192, 0, 2, 1]])
            .failing("api.example", "no server answered")
            .with("api.example", [[127, 0, 0, 1]]);
        let look = || finished(resolver.addresses("api.example"));
        assert_eq!(look(), Ok(vec![[192, 0, 2, 1].into()]));
        assert_eq!(look(), Err(ResolverError::new("no server answered")));
        assert_eq!(look(), Ok(vec![[127, 0, 0, 1].into()]));
        assert_eq!(look(), Ok(vec![[127, 0, 0, 1].into()]));
    }

    #[test]
    fn it_waits_on_the_timer_it_was_given_or_never() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let resolver = FakeResolver::default().timing(&timer);
        let mut wait = pin!(resolver.sleep(Duration::from_secs(5)));
        assert_eq!(poll_once(wait.as_mut()), Poll::Pending);
        clock.advance(Duration::from_secs(5));
        assert_eq!(poll_once(wait.as_mut()), Poll::Ready(()));
        let unset = FakeResolver::default();
        let mut never = pin!(unset.sleep(Duration::ZERO));
        clock.advance(Duration::from_secs(3600));
        assert_eq!(poll_once(never.as_mut()), Poll::Pending);
        assert_eq!(timer.waits(), [Duration::from_secs(5)]);
    }

    #[test]
    fn it_reads_its_timer_s_clock_or_one_that_stands_still() {
        let clock = StoppedClock::default();
        clock.advance(Duration::from_secs(7));
        let resolver = FakeResolver::default().timing(&StoppedTimer::new(&clock));
        assert_eq!(resolver.now(), clock.now());
        assert_ne!(clock.now(), Timestamp::UNIX_EPOCH);
        assert_eq!(FakeResolver::default().now(), Timestamp::UNIX_EPOCH);
    }

    #[test]
    fn a_name_can_stand_for_something_late_or_never() {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let resolver = FakeResolver::default()
            .late(
                "api.example",
                [[192, 0, 2, 1]],
                Duration::from_secs(5),
                &timer,
            )
            .silent("api.example");
        let mut looked = pin!(resolver.addresses("api.example"));
        assert_eq!(poll_once(looked.as_mut()), Poll::Pending);
        clock.advance(Duration::from_secs(5));
        let found = vec![[192, 0, 2, 1].into()];
        assert_eq!(poll_once(looked.as_mut()), Poll::Ready(Ok(found)));
        for _ in 0..3 {
            let mut never = pin!(resolver.addresses("api.example"));
            clock.advance(Duration::from_secs(3600));
            assert_eq!(poll_once(never.as_mut()), Poll::Pending);
        }
    }
}
