//! What a lease does over every key-value store.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_store::{Held, Kv, Lease, Taken};

use super::kv::cleared;
use super::{Failure, ensure, together};
use crate::FakeClock;

crate::suite! {
    /// What a [`Lease`] does over every [`Kv`]: one runner holds it at a
    /// time, its holder alone renews and releases it, one past its time is
    /// taken over and lost to its old holder, and of the runners that ask at
    /// once one holds it. A lease is only as sound as the conditional write
    /// beneath it, so a store that passes [`kv_conformance`](super::kv_conformance)
    /// and fails here is one whose write a lease cannot stand on.
    ///
    /// The time is a fake clock's, moved by the cases, so nothing waits. Each
    /// case keeps to keys under `lunarlight-conformance` and clears them first.
    pub fn lease_conformance<K: Kv>:
        one_runner_holds_a_lease_at_a_time,
        a_holder_renews_and_releases_its_lease,
        a_lease_past_its_time_is_taken_over,
        of_runners_that_ask_at_once_one_holds_the_lease,
        of_runners_that_take_over_at_once_one_holds_the_lease,
}

/// How many runners ask at once.
const RUNNERS: u8 = 4;

/// How long each lease holds.
const LIFETIME: Duration = Duration::from_secs(600);

/// A second short of it.
const ALMOST: Duration = Duration::from_secs(599);

/// How long a holder works before it renews its lease.
const WORK: Duration = Duration::from_secs(60);

/// The instant every case starts at.
fn start() -> Timestamp {
    Timestamp::UNIX_EPOCH
}

/// The lease of the case `name`, on its own clock, with nothing at its key.
async fn leased<'a, K: Kv>(
    kv: &'a K,
    clock: &'a FakeClock,
    name: &str,
) -> Result<Lease<&'a K, &'a FakeClock>, Failure> {
    let key = cleared(kv, name).await?;
    Ok(Lease::new(kv, clock, key, LIFETIME)?)
}

fn held(taken: Taken, what: &str) -> Result<Held, Failure> {
    match taken {
        Taken::Held(held) => Ok(held),
        _ => Err(Failure::new(what)),
    }
}

async fn one_runner_holds_a_lease_at_a_time<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let lease = leased(kv, &clock, "lease-held").await?;
    let first = held(
        lease.take("runner-1").await?,
        "a lease nobody held was not taken",
    )?;
    ensure(
        first.until() == start().checked_add(LIFETIME)?,
        "a lease does not hold for its lifetime",
    )?;
    clock.advance(ALMOST);
    ensure(
        matches!(lease.take("runner-2").await?, Taken::Busy { ref holder, .. } if holder == "runner-1"),
        "a lease in its time was taken by another",
    )
}

async fn a_holder_renews_and_releases_its_lease<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let lease = leased(kv, &clock, "lease-renewed").await?;
    let first = held(
        lease.take("runner-1").await?,
        "a lease nobody held was not taken",
    )?;
    clock.advance(WORK);
    let renewed = lease.renew(&first).await?;
    let renewed = renewed.ok_or_else(|| Failure::new("its holder did not renew a lease"))?;
    ensure(
        renewed.until() == first.until().checked_add(WORK)?,
        "a renewed lease does not hold for its lifetime from then",
    )?;
    ensure(
        lease.renew(&first).await?.is_none(),
        "a lease was renewed as it was before its renewal",
    )?;
    ensure(
        lease.release(renewed.clone()).await?,
        "its holder did not release a lease",
    )?;
    ensure(!lease.release(renewed).await?, "a lease was released twice")?;
    held(
        lease.take("runner-2").await?,
        "a released lease was not taken",
    )?;
    Ok(())
}

async fn a_lease_past_its_time_is_taken_over<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let lease = leased(kv, &clock, "lease-taken-over").await?;
    let stale = held(
        lease.take("runner-1").await?,
        "a lease nobody held was not taken",
    )?;
    clock.advance(LIFETIME);
    let taken = held(
        lease.take("runner-2").await?,
        "a lease past its time was not taken over",
    )?;
    ensure(
        lease.renew(&stale).await?.is_none(),
        "the old holder renewed a lease taken over",
    )?;
    ensure(
        !lease.release(stale).await?,
        "the old holder released a lease taken over",
    )?;
    ensure(
        lease.renew(&taken).await?.is_some(),
        "the new holder could not renew a lease it took over",
    )
}

/// How many of `takes` hold the lease.
fn holders(takes: Vec<Result<Taken, lunarlight_store::StoreError>>) -> Result<usize, Failure> {
    let mut holders = 0_usize;
    for taken in takes {
        if matches!(taken?, Taken::Held(_)) {
            holders = holders.saturating_add(1);
        }
    }
    Ok(holders)
}

async fn of_runners_that_ask_at_once_one_holds_the_lease<K: Kv>(kv: &K) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let lease = leased(kv, &clock, "lease-raced").await?;
    let names: Vec<String> = (0..RUNNERS)
        .map(|runner| format!("runner-{runner}"))
        .collect();
    let takes = together(names.iter().map(|name| lease.take(name))).await;
    ensure(
        holders(takes)? == 1,
        "other than one of them holds the lease",
    )
}

async fn of_runners_that_take_over_at_once_one_holds_the_lease<K: Kv>(
    kv: &K,
) -> Result<(), Failure> {
    let clock = FakeClock::at(start());
    let lease = leased(kv, &clock, "lease-raced-over").await?;
    held(
        lease.take("runner-old").await?,
        "a lease nobody held was not taken",
    )?;
    clock.advance(LIFETIME);
    let names: Vec<String> = (0..RUNNERS)
        .map(|runner| format!("runner-{runner}"))
        .collect();
    let takes = together(names.iter().map(|name| lease.take(name))).await;
    ensure(
        holders(takes)? == 1,
        "other than one of them took over the lease",
    )
}

#[cfg(test)]
mod tests;
