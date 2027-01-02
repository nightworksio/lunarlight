use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;

/// Longer than any case may take, so a case that waits for it fails.
const NEVER: Duration = Duration::from_secs(3600);

/// An attempt that connects to `value` after `after`.
fn connects(value: u8, after: Duration) -> Attempt<'static, u8> {
    Box::pin(async move {
        tokio::time::sleep(after).await;
        Ok(value)
    })
}

/// An attempt that fails at once, saying `why`.
fn fails(why: &'static str) -> Attempt<'static, u8> {
    Box::pin(async move { Err(io::Error::other(why)) })
}

/// An attempt that never answers, as a silent address does.
fn silent() -> Attempt<'static, u8> {
    Box::pin(std::future::pending())
}

/// An attempt that says it began, and connects at once.
fn begins(begun: &Arc<AtomicBool>, value: u8) -> Attempt<'static, u8> {
    let begun = Arc::clone(begun);
    Box::pin(async move {
        begun.store(true, Ordering::SeqCst);
        Ok(value)
    })
}

/// An attempt that never answers, and counts the polls it is given.
fn counted(polls: &Arc<AtomicUsize>) -> Attempt<'static, u8> {
    let polls = Arc::clone(polls);
    Box::pin(poll_fn(move |_| {
        polls.fetch_add(1, Ordering::SeqCst);
        Poll::Pending
    }))
}

/// What `attempts` come to, failing the case where they take a second.
async fn race(attempts: Vec<Attempt<'static, u8>>, head_start: Duration) -> Result<u8, String> {
    tokio::time::timeout(Duration::from_secs(1), raced(attempts, head_start))
        .await
        .expect("the race was decided within a second")
        .map_err(|error| error.to_string())
}

#[tokio::test]
async fn an_address_that_never_answers_costs_a_head_start_and_no_more() {
    let raced = race(
        vec![silent(), connects(2, Duration::ZERO)],
        Duration::from_millis(10),
    )
    .await;
    assert_eq!(raced, Ok(2));
}

#[tokio::test]
async fn an_attempt_that_fails_gives_the_next_its_turn_at_once() {
    assert_eq!(
        race(vec![fails("refused"), connects(2, Duration::ZERO)], NEVER).await,
        Ok(2)
    );
    let behind_a_silent_one = vec![silent(), fails("refused"), connects(3, Duration::ZERO)];
    assert_eq!(
        race(behind_a_silent_one, Duration::from_millis(10)).await,
        Ok(3)
    );
}

#[tokio::test]
async fn an_attempt_that_connects_within_its_head_start_is_raced_by_none() {
    let begun = Arc::new(AtomicBool::new(false));
    let raced = race(
        vec![connects(1, Duration::from_millis(20)), begins(&begun, 2)],
        NEVER,
    )
    .await;
    assert_eq!(raced, Ok(1));
    assert!(!begun.load(Ordering::SeqCst), "the next attempt began");
}

#[tokio::test]
async fn a_race_that_waits_is_polled_only_as_it_is_woken() {
    let polls = Arc::new(AtomicUsize::new(0));
    let at_once: Attempt<'static, u8> = Box::pin(std::future::ready(Ok(2)));
    let raced = race(vec![counted(&polls), at_once], Duration::from_millis(50)).await;
    assert_eq!(raced, Ok(2));
    // As it begins, and as the head start wakes the race to begin the next.
    assert_eq!(
        polls.load(Ordering::SeqCst),
        2,
        "the race spun as it waited"
    );
}

#[tokio::test]
async fn the_first_to_connect_is_taken_whichever_began_first() {
    let raced = race(
        vec![
            connects(1, Duration::from_millis(500)),
            connects(2, Duration::ZERO),
        ],
        Duration::from_millis(10),
    )
    .await;
    assert_eq!(raced, Ok(2));
}

#[tokio::test]
async fn where_none_connects_the_last_to_fail_says_why() {
    assert_eq!(
        race(vec![fails("refused"), fails("unreachable")], NEVER).await,
        Err("unreachable".to_owned())
    );
    assert_eq!(
        race(Vec::new(), NEVER).await,
        Err("there is nowhere to connect to".to_owned())
    );
}

fn at(address: IpAddr) -> SocketAddr {
    SocketAddr::new(address, 443)
}

#[test]
fn the_families_take_turns_the_first_answered_first() {
    let v6 = |last: u16| {
        at(IpAddr::V6(Ipv6Addr::new(
            0x2001, 0xdb8, 0, 0, 0, 0, 0, last,
        )))
    };
    let v4 = |last: u8| at(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)));
    assert_eq!(
        interleaved(vec![v6(1), v6(2), v6(3), v4(1), v4(2)]),
        [v6(1), v4(1), v6(2), v4(2), v6(3)]
    );
    assert_eq!(
        interleaved(vec![v4(1), v4(2), v6(1)]),
        [v4(1), v6(1), v4(2)]
    );
    assert_eq!(interleaved(vec![v4(1), v4(2)]), [v4(1), v4(2)]);
    assert_eq!(interleaved(Vec::new()), []);
}
