//! What limits on requests coming in do over every key-value store.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_store::{
    Attempts, Kv, Limit, Limiter, Pair, Rate, RecordError, Stamped, StoreError, Verdict,
    Versionstamp, Window,
};

use super::kv::{cleared, key};
use super::{Failure, ensure, together};
use crate::StoppedClock;

crate::suite! {
    /// What a [`Limiter`] does over every [`Kv`]: a subject's burst goes and
    /// the request after it is refused with the wait the rate says, a bucket
    /// fills again by its rate, each subject and each limit keeps a bucket
    /// of its own, a chain refused by a later limit gives back what the
    /// earlier ones took, a full bucket is swept away and one taken from as
    /// it is swept is not, and of the isolates that ask at once no more go
    /// than the burst. A fixed window lets what it holds through and
    /// starts again at the next, refuses the rest until it ends and says
    /// its first refusal once, to one isolate of those refused at once,
    /// gives nothing back to a window that ended, and is swept once it
    /// ended. A limit is only as sound
    /// as the conditional write beneath it, so a store that passes
    /// [`kv_conformance`](super::kv_conformance) and fails here is one whose
    /// write a limit cannot stand on.
    ///
    /// The time is a fake clock's, moved by the cases, so nothing waits.
    /// Each case keeps to keys under `lunarlight-conformance` and clears
    /// them first.
    pub fn limit_conformance<K: Kv>:
        a_subject_s_burst_goes_and_the_next_request_is_refused,
        a_bucket_fills_again_by_its_rate,
        each_subject_and_each_limit_keeps_a_bucket_of_its_own,
        a_chain_refused_by_a_later_limit_gives_back_what_it_took,
        a_full_bucket_is_swept_away,
        a_bucket_taken_from_while_it_is_swept_keeps_its_count,
        of_isolates_that_ask_at_once_no_more_go_than_the_burst,
        a_window_lets_what_it_holds_through_and_starts_again_at_the_next,
        a_window_refuses_the_rest_until_it_ends_and_says_its_first_refusal_once,
        of_isolates_that_take_a_window_at_once_no_more_go_and_one_is_first,
        of_isolates_refused_at_once_one_marks_the_window_first,
        a_window_that_ended_is_given_nothing_back,
        a_window_that_ended_is_swept_away,
}

/// How many isolates ask at once.
const ISOLATES: u32 = 6;

/// How many requests a bucket holds.
const BURST: u32 = 3;

/// How long a bucket takes to gain one back.
const EVERY: Duration = Duration::from_secs(1);

/// A second, a window's last before it ends.
const SECOND: Duration = Duration::from_secs(1);

/// How long a window is.
const MINUTE: Duration = Duration::from_secs(60);

/// The instant every case starts at.
const START: Timestamp = Timestamp::UNIX_EPOCH;

/// Three at once, then one a second.
fn limit(name: &str) -> Limit {
    Limit::new(name, Rate::every(EVERY).burst(BURST))
}

/// As many as a bucket holds in each minute.
fn window(name: &str) -> Limit {
    Limit::new(name, Window::of(MINUTE).holds(BURST))
}

/// The limiter of the case `name`, on its own clock, with nothing under its
/// prefix. Each change is tried once for each isolate that may race it, so
/// that a store that lets one of them win each time settles every one.
async fn limiter<'a, K: Kv>(
    kv: &'a K,
    clock: &'a StoppedClock,
    name: &str,
) -> Result<Limiter<&'a K, &'a StoppedClock>, Failure> {
    let prefix = cleared(kv, name).await?;
    let attempts = Attempts::new(ISOLATES).ok_or_else(|| Failure::new("no isolates race"))?;
    Ok(Limiter::new(kv, clock, prefix).trying(attempts))
}

/// Whether `limit` lets one more request of `subject` go.
async fn goes<K: Kv>(
    limiter: &Limiter<&K, &StoppedClock>,
    limit: &Limit,
    subject: &str,
) -> Result<Verdict, Failure> {
    Ok(limiter.admit(&[(limit, subject)], 1).await?)
}

async fn a_subject_s_burst_goes_and_the_next_request_is_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-burst").await?;
    let limit = limit("burst");
    for left in (0..BURST).rev() {
        let verdict = goes(&limiter, &limit, "a").await?;
        ensure(verdict.admitted(), "a request within the burst was refused")?;
        let counted = verdict.remaining() == left;
        ensure(counted, "a request within the burst left another count")?;
    }
    let refused = goes(&limiter, &limit, "a").await?;
    ensure(!refused.admitted(), "a request past the burst went")?;
    ensure(
        refused.wait() == Some(EVERY),
        "a request past the burst was told another wait than the rate's",
    )
}

async fn a_bucket_fills_again_by_its_rate<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-filled").await?;
    let limit = limit("filled");
    let whole = limiter.admit(&[(&limit, "a")], BURST).await?.admitted();
    ensure(whole, "a whole burst at once was refused")?;
    clock.advance(EVERY);
    let gained = goes(&limiter, &limit, "a").await?.admitted();
    ensure(gained, "a bucket gained no request back in its interval")?;
    ensure(
        !goes(&limiter, &limit, "a").await?.admitted(),
        "a bucket gained more than one request back in its interval",
    )
}

async fn each_subject_and_each_limit_keeps_a_bucket_of_its_own<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-apart").await?;
    let (first, second) = (limit("first"), limit("second"));
    let whole = limiter.admit(&[(&first, "a")], BURST).await?.admitted();
    ensure(whole, "a whole burst at once was refused")?;
    let apart = goes(&limiter, &first, "b").await?.remaining() == BURST.saturating_sub(1);
    ensure(apart, "another subject shared a subject's bucket")?;
    ensure(
        goes(&limiter, &second, "a").await?.remaining() == BURST.saturating_sub(1),
        "another limit shared a limit's bucket",
    )
}

async fn a_chain_refused_by_a_later_limit_gives_back_what_it_took<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-chained").await?;
    let (everyone, each) = (limit("everyone"), limit("each"));
    let whole = limiter.admit(&[(&each, "a")], BURST).await?.admitted();
    ensure(whole, "a whole burst at once was refused")?;
    let refused = limiter.admit(&[(&everyone, ""), (&each, "a")], 1).await?;
    ensure(!refused.admitted(), "a chain went past an empty limit")?;
    let by_it = refused.limit() == Some(1);
    ensure(by_it, "the empty limit did not refuse the chain")?;
    ensure(
        goes(&limiter, &everyone, "").await?.remaining() == BURST.saturating_sub(1),
        "a refused request kept what an earlier limit took for it",
    )
}

async fn a_full_bucket_is_swept_away<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-swept").await?;
    let limit = limit("swept");
    goes(&limiter, &limit, "a").await?;
    let kept = limiter.sweep(&limit).await? == 0;
    ensure(kept, "a bucket that was not full was swept")?;
    clock.advance(EVERY);
    let swept = limiter.sweep(&limit).await? == 1;
    ensure(swept, "a full bucket was not swept")?;
    let once = limiter.sweep(&limit).await? == 0;
    ensure(once, "a swept bucket was swept again")?;
    ensure(
        goes(&limiter, &limit, "a").await?.remaining() == BURST.saturating_sub(1),
        "a swept subject did not start full",
    )
}

/// A request or a sweep, as one of several that run at once.
type Asked<'a> = Pin<Box<dyn Future<Output = Result<(), RecordError>> + 'a>>;

async fn a_bucket_taken_from_while_it_is_swept_keeps_its_count<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-taken").await?;
    let limit = limit("taken");
    goes(&limiter, &limit, "a").await?;
    clock.advance(EVERY);
    // The request reads first and the sweep after it, so on a store that
    // waits between a read and a write the sweep reads the full bucket the
    // request is about to take from.
    let asked: [Asked<'_>; 2] = [
        Box::pin(async { limiter.admit(&[(&limit, "a")], 1).await.map(drop) }),
        Box::pin(async { limiter.sweep(&limit).await.map(drop) }),
    ];
    for done in together(asked).await {
        done?;
    }
    ensure(
        goes(&limiter, &limit, "a").await?.remaining() == BURST.saturating_sub(2),
        "a bucket swept as it was taken from lost what was taken",
    )
}

/// How many of `verdicts` let their request go.
fn admitted(verdicts: Vec<Result<Verdict, RecordError>>) -> Result<u32, Failure> {
    let mut admitted = 0_u32;
    for verdict in verdicts {
        if verdict?.admitted() {
            admitted = admitted.saturating_add(1);
        }
    }
    Ok(admitted)
}

async fn of_isolates_that_ask_at_once_no_more_go_than_the_burst<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "limit-raced").await?;
    let limit = limit("raced");
    let chain = [(&limit, "a")];
    let asked = together((0..ISOLATES).map(|_| limiter.admit(&chain, 1))).await;
    ensure(
        admitted(asked)? == BURST,
        "other than the burst went of the isolates that asked at once",
    )
}

async fn a_window_lets_what_it_holds_through_and_starts_again_at_the_next<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-counted").await?;
    let limit = window("counted");
    for left in (0..BURST).rev() {
        let verdict = goes(&limiter, &limit, "a").await?;
        ensure(verdict.admitted(), "a request a window holds was refused")?;
        let counted = verdict.remaining() == left;
        ensure(counted, "a request a window holds left another count")?;
        let ends = verdict.full_in() == MINUTE;
        ensure(ends, "a window's request was told another end")?;
    }
    clock.advance(MINUTE);
    let again = goes(&limiter, &limit, "a").await?;
    let opened = again.admitted();
    ensure(opened, "the next window refused its first request")?;
    let anew = again.remaining() == BURST.saturating_sub(1);
    ensure(anew, "the next window did not start from none")
}

async fn a_window_refuses_the_rest_until_it_ends_and_says_its_first_refusal_once<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-refused").await?;
    let limit = window("refused");
    let whole = limiter.admit(&[(&limit, "a")], BURST).await?.admitted();
    ensure(whole, "all a window holds at once was refused")?;
    clock.advance(Duration::from_secs(15));
    let refused = goes(&limiter, &limit, "a").await?;
    ensure(!refused.admitted(), "a request past a window's count went")?;
    let waits = refused.wait() == Some(Duration::from_secs(45));
    ensure(waits, "a refusal was told to wait past its window")?;
    let first = refused.first();
    ensure(first, "a window's first refusal was not said to be")?;
    let again = goes(&limiter, &limit, "a").await?;
    let went = again.admitted();
    ensure(!went, "a second request past a window's count went")?;
    let told = again.first();
    ensure(!told, "a window's second refusal was said to be first")?;
    clock.advance(Duration::from_secs(45));
    let after = goes(&limiter, &limit, "a").await?.admitted();
    ensure(after, "a request was refused after its window ended")
}

/// How many of `verdicts` were said to be the first refusal of a window.
fn firsts(verdicts: &[Result<Verdict, RecordError>]) -> usize {
    verdicts
        .iter()
        .filter(|verdict| verdict.as_ref().is_ok_and(Verdict::first))
        .count()
}

async fn of_isolates_that_take_a_window_at_once_no_more_go_and_one_is_first<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-raced").await?;
    let limit = window("raced");
    let chain = [(&limit, "a")];
    let asked = together((0..ISOLATES).map(|_| limiter.admit(&chain, 1))).await;
    let first = firsts(&asked) == 1;
    let counted = admitted(asked)? == BURST;
    ensure(counted, PAST_COUNT)?;
    ensure(first, FIRST)
}

/// Why a case fails where more or fewer isolates that took a window at
/// once went than it holds.
const PAST_COUNT: &str = "other than a window's count went of the isolates that asked at once";

/// Why a case fails where other than one isolate of those refused at once
/// is told it was the first.
const FIRST: &str = "other than one of the isolates refused at once was told it was first";

async fn of_isolates_refused_at_once_one_marks_the_window_first<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-marked").await?;
    let limit = window("marked");
    let whole = limiter.admit(&[(&limit, "a")], BURST).await?.admitted();
    ensure(whole, "all a window holds at once was refused")?;
    let chain = [(&limit, "a")];
    let asked = together((0..ISOLATES).map(|_| limiter.admit(&chain, 1))).await;
    let first = firsts(&asked) == 1;
    let none = admitted(asked)? == 0;
    ensure(none, "a request went of a window that held no more")?;
    ensure(first, FIRST)
}

async fn a_window_that_ended_is_given_nothing_back<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-ended").await?;
    let (limit, each) = (window("ended"), limit("each"));
    clock.advance(MINUTE.saturating_sub(SECOND));
    let whole = limiter.admit(&[(&each, "a")], BURST).await?.admitted();
    ensure(whole, "a whole burst at once was refused")?;
    // Another isolate, whose clock is in the next window, takes from it
    // after this one took from its own and before the bucket refused: the
    // window's read and write are calls 0 and 1, the bucket's read 2.
    let later = StoppedClock::at(START);
    later.advance(MINUTE);
    let other = Limiter::new(kv, &later, key(&["window-ended"]));
    let between = Between {
        kv,
        calls: AtomicUsize::new(0),
        at: 2,
        took: AtomicBool::new(false),
        other: &other,
        limit: &limit,
    };
    let interleaved = Limiter::new(&between, &clock, key(&["window-ended"]));
    let refused = interleaved.admit(&[(&limit, "a"), (&each, "a")], 1).await?;
    ensure(!refused.admitted(), "a chain went past an empty bucket")?;
    let by_it = refused.limit() == Some(1);
    ensure(by_it, "the empty bucket did not refuse the chain")?;
    let took = between.took.load(Ordering::SeqCst);
    ensure(took, "the other isolate did not take from the next window")?;
    let kept = goes(&other, &limit, "a").await?.remaining() == BURST.saturating_sub(2);
    ensure(kept, "a window that ended was given back to the next one")
}

async fn a_window_that_ended_is_swept_away<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = StoppedClock::at(START);
    let limiter = limiter(kv, &clock, "window-swept").await?;
    let limit = window("swept");
    goes(&limiter, &limit, "a").await?;
    let kept = limiter.sweep(&limit).await? == 0;
    ensure(kept, "a window that had not ended was swept")?;
    clock.advance(MINUTE);
    goes(&limiter, &limit, "b").await?;
    let swept = limiter.sweep(&limit).await? == 1;
    ensure(swept, "other than the window that ended was swept")?;
    let once = limiter.sweep(&limit).await? == 0;
    ensure(once, "a swept window was swept again")?;
    let anew = goes(&limiter, &limit, "a").await?.remaining() == BURST.saturating_sub(1);
    ensure(anew, "a swept subject did not start from none")?;
    let kept = goes(&limiter, &limit, "b").await?.remaining() == BURST.saturating_sub(2);
    ensure(
        kept,
        "a window that had not ended lost its count to a sweep",
    )
}

/// A store over another where, before the call to it numbered `at`, the
/// first being 0, `other` takes a request from `limit` for the subject
/// `a`: another isolate, between two steps of this one.
struct Between<'a, K> {
    kv: &'a K,
    calls: AtomicUsize,
    at: usize,
    took: AtomicBool,
    other: &'a Limiter<&'a K, &'a StoppedClock>,
    limit: &'a Limit,
}

impl<K: Kv> Between<'_, K> {
    /// Counts a call, and lets the other isolate take its turn before the
    /// one it is due before.
    async fn call(&self) -> Result<(), StoreError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) != self.at {
            return Ok(());
        }
        let verdict = self
            .other
            .admit(&[(self.limit, "a")], 1)
            .await
            .map_err(|_| StoreError::unavailable("the other isolate could not take its turn"))?;
        self.took.store(verdict.admitted(), Ordering::SeqCst);
        Ok(())
    }
}

impl<K: Kv> Kv for Between<'_, K> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        self.call().await?;
        self.kv.get(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        self.call().await?;
        self.kv.set_if(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        self.call().await?;
        self.kv.delete_if(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        self.call().await?;
        self.kv.list(prefix).await
    }
}

#[cfg(test)]
mod tests;
