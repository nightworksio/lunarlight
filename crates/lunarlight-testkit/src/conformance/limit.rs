//! What limits on requests coming in do over every key-value store.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_store::{Attempts, Kv, Limit, Limiter, Rate, RecordError, Verdict};

use super::kv::cleared;
use super::{Failure, ensure, together};
use crate::FakeClock;

crate::suite! {
    /// What a [`Limiter`] does over every [`Kv`]: a subject's burst goes and
    /// the request after it is refused with the wait the rate says, a bucket
    /// fills again by its rate, each subject and each limit keeps a bucket
    /// of its own, a chain refused by a later limit gives back what the
    /// earlier ones took, a full bucket is swept away and one taken from as
    /// it is swept is not, and of the isolates that ask at once no more go
    /// than the burst. A limit is only as sound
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
}

/// How many isolates ask at once.
const ISOLATES: u32 = 6;

/// How many requests a bucket holds.
const BURST: u32 = 3;

/// How long a bucket takes to gain one back.
const EVERY: Duration = Duration::from_secs(1);

/// The instant every case starts at.
fn start() -> Timestamp {
    Timestamp::UNIX_EPOCH
}

/// Three at once, then one a second.
fn limit(name: &str) -> Limit {
    Limit::new(name, Rate::every(EVERY).burst(BURST))
}

/// The limiter of the case `name`, on its own clock, with nothing under its
/// prefix. Each change is tried once for each isolate that may race it, so
/// that a store that lets one of them win each time settles every one.
async fn limiter<'a, K: Kv>(
    kv: &'a K,
    clock: &'a FakeClock,
    name: &str,
) -> Result<Limiter<&'a K, &'a FakeClock>, Failure> {
    let prefix = cleared(kv, name).await?;
    let attempts = Attempts::new(ISOLATES).ok_or_else(|| Failure::new("no isolates race"))?;
    Ok(Limiter::new(kv, clock, prefix).trying(attempts))
}

/// Whether `limit` lets one more request of `subject` go.
async fn goes<K: Kv>(
    limiter: &Limiter<&K, &FakeClock>,
    limit: &Limit,
    subject: &str,
) -> Result<Verdict, Failure> {
    Ok(limiter.admit(&[(limit, subject)], 1).await?)
}

async fn a_subject_s_burst_goes_and_the_next_request_is_refused<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-burst").await?;
    let limit = limit("burst");
    for left in (0..BURST).rev() {
        let verdict = goes(&limiter, &limit, "a").await?;
        ensure(verdict.admitted(), "a request within the burst was refused")?;
        ensure(
            verdict.remaining() == left,
            "a request within the burst left another count than it should",
        )?;
    }
    let refused = goes(&limiter, &limit, "a").await?;
    ensure(!refused.admitted(), "a request past the burst went")?;
    ensure(
        refused.wait() == Some(EVERY),
        "a request past the burst was told another wait than the rate's",
    )
}

async fn a_bucket_fills_again_by_its_rate<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-filled").await?;
    let limit = limit("filled");
    ensure(
        limiter.admit(&[(&limit, "a")], BURST).await?.admitted(),
        "a whole burst at once was refused",
    )?;
    clock.advance(EVERY);
    ensure(
        goes(&limiter, &limit, "a").await?.admitted(),
        "a bucket did not gain a request back in its interval",
    )?;
    ensure(
        !goes(&limiter, &limit, "a").await?.admitted(),
        "a bucket gained more than one request back in its interval",
    )
}

async fn each_subject_and_each_limit_keeps_a_bucket_of_its_own<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-apart").await?;
    let (first, second) = (limit("first"), limit("second"));
    ensure(
        limiter.admit(&[(&first, "a")], BURST).await?.admitted(),
        "a whole burst at once was refused",
    )?;
    ensure(
        goes(&limiter, &first, "b").await?.remaining() == BURST.saturating_sub(1),
        "another subject shared a subject's bucket",
    )?;
    ensure(
        goes(&limiter, &second, "a").await?.remaining() == BURST.saturating_sub(1),
        "another limit shared a limit's bucket",
    )
}

async fn a_chain_refused_by_a_later_limit_gives_back_what_it_took<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-chained").await?;
    let (everyone, each) = (limit("everyone"), limit("each"));
    ensure(
        limiter.admit(&[(&each, "a")], BURST).await?.admitted(),
        "a whole burst at once was refused",
    )?;
    let refused = limiter.admit(&[(&everyone, ""), (&each, "a")], 1).await?;
    ensure(
        !refused.admitted() && refused.limit() == Some(1),
        "a chain was not refused by the limit whose bucket was empty",
    )?;
    ensure(
        goes(&limiter, &everyone, "").await?.remaining() == BURST.saturating_sub(1),
        "a refused request kept what an earlier limit took for it",
    )
}

async fn a_full_bucket_is_swept_away<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-swept").await?;
    let limit = limit("swept");
    goes(&limiter, &limit, "a").await?;
    ensure(
        limiter.sweep(&limit).await? == 0,
        "a bucket that was not full was swept",
    )?;
    clock.advance(EVERY);
    ensure(
        limiter.sweep(&limit).await? == 1,
        "a full bucket was not swept",
    )?;
    ensure(
        limiter.sweep(&limit).await? == 0,
        "a swept bucket was swept again",
    )?;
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
    let clock = FakeClock::at(start());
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
    let clock = FakeClock::at(start());
    let limiter = limiter(kv, &clock, "limit-raced").await?;
    let limit = limit("raced");
    let chain = [(&limit, "a")];
    let asked = together((0..ISOLATES).map(|_| limiter.admit(&chain, 1))).await;
    ensure(
        admitted(asked)? == BURST,
        "other than the burst went of the isolates that asked at once",
    )
}

#[cfg(test)]
mod tests;
