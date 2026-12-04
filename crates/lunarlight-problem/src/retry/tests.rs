use super::*;

const STANDARD: Retry = Retry::STANDARD;

#[test]
fn each_failure_but_the_last_is_worth_another_go_after_a_longer_wait() {
    assert_eq!(STANDARD.again(1), Some(Duration::from_millis(200)));
    assert_eq!(STANDARD.again(2), Some(Duration::from_millis(400)));
    assert_eq!(STANDARD.again(3), None, "the attempts are spent");
    assert_eq!(STANDARD.again(4), None, "and stay spent");
}

#[test]
fn nothing_has_been_tried_at_zero_attempts_so_there_is_nothing_to_retry() {
    // Guards the caller that asks before it has tried: a policy that answered
    // "wait, then try again" to something never attempted would turn its
    // first attempt into a delayed one.
    assert_eq!(STANDARD.again(0), None);
}

#[test]
fn the_standard_flurry_fits_inside_somebody_watching_a_check_run() {
    let waited: Duration = (1..STANDARD.attempts)
        .filter_map(|attempt| STANDARD.again(attempt))
        .sum();
    assert_eq!(waited, Duration::from_millis(600));
    assert_eq!(Retry::default(), STANDARD);
}

#[test]
fn a_policy_of_its_own_tries_as_often_and_waits_as_long_as_it_says() {
    let patient = Retry {
        attempts: 5,
        wait: Duration::from_secs(1),
    };
    assert_eq!(patient.again(4), Some(Duration::from_secs(4)));
    assert_eq!(patient.again(5), None);
    assert_eq!(patient.said(4), None);
    assert_eq!(
        patient.said(5).as_deref(),
        Some("still failing after 5 attempts")
    );
    let endless = Retry {
        attempts: u32::MAX,
        wait: Duration::MAX,
    };
    assert_eq!(endless.again(9), Some(Duration::MAX));
}

#[test]
fn only_something_tried_to_exhaustion_is_called_persistent() {
    assert_eq!(STANDARD.said(1), None, "nobody tried twice");
    assert_eq!(STANDARD.said(2), None);
    assert_eq!(
        STANDARD.said(3).as_deref(),
        Some("still failing after 3 attempts")
    );
    let once = Retry {
        attempts: 1,
        ..STANDARD
    };
    assert_eq!(once.said(1), None, "one attempt is no persistence");
    assert!(once.said(2).is_some());
}
