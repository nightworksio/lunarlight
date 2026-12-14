use super::*;

const STEADY: Backoff = Backoff::new(Duration::from_secs(2), Duration::from_secs(5));

#[test]
fn a_wait_doubles_up_to_the_longest() {
    let waits: Vec<Duration> = (0..4).map(|failures| STEADY.wait(failures, None)).collect();
    assert_eq!(waits, [2, 4, 5, 5].map(Duration::from_secs));
    assert_eq!(STEADY.wait(u32::MAX, Some(0)), Duration::from_secs(5));
    let doubling_past_any_duration = Backoff::new(Duration::MAX, Duration::MAX);
    assert_eq!(doubling_past_any_duration.wait(1, None), Duration::MAX);
}

#[test]
fn a_longest_shorter_than_the_first_is_the_first() {
    let backwards = Backoff {
        longest: Duration::from_secs(1),
        ..STEADY
    };
    assert_eq!(backwards.wait(3, None), Duration::from_secs(2));
}

#[test]
fn a_jittered_wait_falls_between_half_of_it_and_all_of_it() {
    let jittered = Backoff {
        jitter: true,
        ..STEADY
    };
    assert_eq!(jittered.wait(0, Some(0)), Duration::from_secs(1));
    assert_eq!(jittered.wait(0, Some(32_768)), Duration::from_millis(1_500));
    assert_eq!(
        jittered.wait(0, Some(u16::MAX)),
        Duration::from_millis(1_999)
    );
    assert_eq!(jittered.wait(0, None), Duration::from_secs(2));
    assert_eq!(STEADY.wait(0, Some(0)), Duration::from_secs(2));
    let odd = Backoff {
        first: Duration::from_millis(3),
        ..jittered
    };
    assert_eq!(odd.wait(0, Some(u16::MAX)), Duration::from_millis(1));
}

#[test]
fn the_standard_waits_a_second_to_a_minute_jittered() {
    assert_eq!(Backoff::default(), Backoff::STANDARD);
    assert_eq!(
        Backoff::STANDARD,
        Backoff {
            first: Duration::from_secs(1),
            longest: Duration::from_mins(1),
            jitter: true,
        }
    );
}

#[test]
fn a_backoff_made_new_is_not_jittered() {
    let made = Backoff::new(Duration::from_secs(2), Duration::from_secs(5));
    assert_eq!(
        made,
        Backoff {
            first: Duration::from_secs(2),
            longest: Duration::from_secs(5),
            jitter: false,
        }
    );
    assert_eq!(made.wait(1, Some(0)), Duration::from_secs(4));
}
