//! Time that moves when a test moves it.

use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{Clock, Timer};

use crate::held::Held;

/// A [`Clock`] that stands still until it is told otherwise. Its clones tell the
/// same time.
#[derive(Debug, Clone, Default)]
pub struct StoppedClock(Arc<Held<Time>>);

/// The time of day, and apart from it how much time has passed: a host sets its
/// clock, and no wait is shorter for it.
#[derive(Default)]
struct Time {
    now: Timestamp,
    passed: Duration,
    waits: Vec<Duration>,
    /// Who waits, by when it is over and then by who asked first.
    waiting: BTreeMap<(Duration, usize), Waker>,
}

impl StoppedClock {
    /// A clock at `now`. The default is at the Unix epoch.
    #[must_use]
    pub fn at(now: Timestamp) -> Self {
        let clock = Self::default();
        clock.set(now);
        clock
    }

    /// Sets the clock to `now`, as a host does that corrects its own, forwards or
    /// back. No time passes, so no wait is over.
    pub fn set(&self, now: Timestamp) {
        self.0.lock().now = now;
    }

    /// Lets `by` pass. Each [`StoppedTimer`] of this clock wakes who has waited long
    /// enough: the shortest wait first, and of two that end together the one that
    /// was asked for first.
    pub fn advance(&self, by: Duration) {
        let mut over = Vec::new();
        {
            let mut time = self.0.lock();
            time.now = time.now.checked_add(by).unwrap_or(Timestamp::MAX);
            let passed = time.passed.saturating_add(by);
            time.passed = passed;
            while let Some(first) = time.waiting.first_entry()
                && first.key().0 <= passed
            {
                over.push(first.remove());
            }
        }
        // Whoever is woken may look at the clock at once, so it is free by then.
        over.into_iter().for_each(Waker::wake);
    }

    /// How long until the next wait is over, where there is one.
    fn next(&self) -> Option<Duration> {
        let time = self.0.lock();
        let ((until, _), _) = time.waiting.first_key_value()?;
        Some(until.saturating_sub(time.passed))
    }
}

impl Clock for StoppedClock {
    fn now(&self) -> Timestamp {
        self.0.lock().now
    }
}

/// A [`Timer`] whose waits are over when its [`StoppedClock`] was advanced by as
/// much.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_clock::{Clock, Timer};
/// use lunarlight_testkit::{StoppedClock, StoppedTimer};
///
/// # lunarlight_testkit::StoppedTimer::default().ran(async {
/// let clock = StoppedClock::default();
/// let timer = StoppedTimer::new(&clock);
/// // A test that only wants the waits to be over lets them be.
/// timer.run(timer.sleep(Duration::from_secs(60))).await;
/// assert_eq!(clock.now().as_second(), 60);
/// assert_eq!(timer.waits(), [Duration::from_secs(60)]);
/// # }).unwrap();
/// ```
#[derive(Debug, Clone, Default)]
pub struct StoppedTimer(StoppedClock);

impl StoppedTimer {
    /// A timer that waits for `clock`.
    #[must_use]
    pub fn new(clock: &StoppedClock) -> Self {
        Self(clock.clone())
    }

    /// The clock it waits for, which a resolver answering on this timer
    /// tells the time by. Only the resolver asks, so it is built with it.
    #[cfg(feature = "egress")]
    pub(crate) const fn clock(&self) -> &StoppedClock {
        &self.0
    }

    /// Every wait that a timer of this clock was asked for, in order.
    #[must_use]
    pub fn waits(&self) -> Vec<Duration> {
        self.0.0.lock().waits.clone()
    }

    /// Runs `work`, and lets time pass whenever all of it waits: as much as the
    /// next wait needs and no more.
    ///
    /// Work that also waits for something else, such as a real connection, is not
    /// known to from here, and its timeout passes at once.
    pub async fn run<F: Future>(&self, work: F) -> F::Output {
        let mut work = pin!(work);
        poll_fn(|context| {
            let woken = Arc::new(Woken {
                yet: AtomicBool::new(false),
                waker: context.waker().clone(),
            });
            let waker = Waker::from(Arc::clone(&woken));
            let answer = work.as_mut().poll(&mut Context::from_waker(&waker));
            // Work that woke itself is not waiting: it gave others a turn.
            if answer.is_pending()
                && !woken.yet.load(Ordering::SeqCst)
                && let Some(next) = self.0.next()
            {
                self.0.advance(next);
                // The wait may be another task's, which then wakes only itself.
                context.waker().wake_by_ref();
            }
            answer
        })
        .await
    }
}

impl StoppedTimer {
    /// What `work` answers, run here on the test's own thread: whenever all
    /// of it waits, as much time passes as the next wait needs and no more,
    /// as [`run`](Self::run) lets it.
    ///
    /// For a test of a component that waits on a [`Timer`], which needs no
    /// runtime to be run this way.
    ///
    /// # Errors
    ///
    /// Where `work` waits for something no wait of this clock ends: it would
    /// never answer.
    pub fn ran<F: Future>(&self, work: F) -> Result<F::Output, crate::StillWaiting> {
        let mut work = pin!(work);
        loop {
            let woken = Arc::new(Woken {
                yet: AtomicBool::new(false),
                waker: Waker::noop().clone(),
            });
            let waker = Waker::from(Arc::clone(&woken));
            if let Poll::Ready(answer) = work.as_mut().poll(&mut Context::from_waker(&waker)) {
                return Ok(answer);
            }
            // Work that woke itself is not waiting: it gave others a turn.
            if woken.yet.load(Ordering::SeqCst) {
                continue;
            }
            let next = self.0.next().ok_or(crate::StillWaiting)?;
            self.0.advance(next);
        }
    }
}

/// A waker that notes whether it was used.
struct Woken {
    yet: AtomicBool,
    waker: Waker,
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.yet.store(true, Ordering::SeqCst);
        self.waker.wake_by_ref();
    }
}

impl StoppedTimer {
    /// Waits until the clock has run `at` since it began, at once where it
    /// has. A wait given up on and asked again waits only what is left, as
    /// what arrives at a time does.
    #[cfg(feature = "socket")]
    pub(crate) async fn until(&self, at: Duration) {
        let passed = self.0.0.lock().passed;
        if let Some(left) = at.checked_sub(passed).filter(|left| !left.is_zero()) {
            self.sleep(left).await;
        }
    }
}

impl Timer for StoppedTimer {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        let mut time = self.0.0.lock();
        time.waits.push(duration);
        Wait {
            clock: self.0.clone(),
            key: (time.passed.saturating_add(duration), time.waits.len()),
        }
    }
}

/// A wait, with its place among those that wait.
struct Wait {
    clock: StoppedClock,
    key: (Duration, usize),
}

impl Future for Wait {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let before = {
            let mut time = self.clock.0.lock();
            if self.key.0 <= time.passed {
                return Poll::Ready(());
            }
            time.waiting.insert(self.key, context.waker().clone())
        };
        // Dropping the last waker of a task may drop the task and the waits in
        // it, each of which asks for the clock.
        drop(before);
        Poll::Pending
    }
}

/// Dropping a wait gives it up.
impl Drop for Wait {
    fn drop(&mut self) {
        let waker = self.clock.0.lock().waiting.remove(&self.key);
        drop(waker);
    }
}

#[cfg(test)]
mod tests;
