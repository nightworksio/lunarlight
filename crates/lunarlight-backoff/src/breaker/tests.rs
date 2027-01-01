use lunarlight_testkit::Seeded;

use super::*;
use crate::Backoff;

/// Two failures, a pause of 10 s doubling to 40 s, not jittered, and a
/// trial held for 5 s.
const TRIP: Trip = Trip {
    failures: 2,
    pause: Backoff::new(Duration::from_secs(10), Duration::from_secs(40)),
    trial: Duration::from_secs(5),
};

/// The time this many milliseconds after 1970.
fn at(ms: i64) -> Timestamp {
    Timestamp::from_millisecond(ms).unwrap()
}

/// A breaker that opened at 0 for 10 s, after two failures about `a` and `b`.
fn opened() -> Breaker {
    let mut breaker = Breaker::CLOSED;
    for name in ["a", "b"] {
        let admitted = breaker.admit(&TRIP, at(0));
        breaker.settle(&TRIP, admitted, Outcome::failed_about(name), at(0), None);
    }
    breaker
}

/// `breaker` after a request let through `now` came to `outcome` at once.
fn asked(breaker: &mut Breaker, now: i64, outcome: Outcome) -> Admission {
    let admitted = breaker.admit(&TRIP, at(now));
    breaker.settle(&TRIP, admitted, outcome, at(now), None);
    admitted
}

#[test]
fn a_closed_breaker_lets_everything_through_and_counts_failures_in_a_row() {
    let mut breaker = Breaker::default();
    assert_eq!(breaker, Breaker::CLOSED);
    let admitted = asked(&mut breaker, 0, Outcome::failed_about("a"));
    assert_eq!(admitted.kind(), AdmissionKind::Closed);
    assert!(admitted.admitted());
    assert_eq!(admitted.until(), None);
    assert_eq!(breaker.failures(), 1);
    assert_eq!(breaker.target(), Some(Target::of("a")));
    assert_eq!(breaker.open_until(), None);
    asked(&mut breaker, 1, Outcome::Answered);
    assert_eq!(breaker, Breaker::CLOSED);
}

#[test]
fn it_opens_at_the_failures_of_the_trip_and_refuses_until_the_pause_is_over() {
    let mut breaker = opened();
    assert_eq!(breaker.failures(), 2);
    assert_eq!(breaker.trips(), 1);
    assert_eq!(breaker.open_until(), Some(at(10_000)));
    let refused = breaker.admit(&TRIP, at(9_999));
    assert_eq!(refused.kind(), AdmissionKind::Open);
    assert!(!refused.admitted());
    assert_eq!(refused.until(), Some(at(10_000)));
    assert_eq!(
        breaker.admit(&TRIP, at(10_000)).kind(),
        AdmissionKind::Trial
    );
}

#[test]
fn no_failures_in_a_trip_is_one() {
    let trip = Trip {
        failures: 0,
        ..TRIP
    };
    let mut breaker = Breaker::CLOSED;
    let admitted = breaker.admit(&trip, at(0));
    breaker.settle(&trip, admitted, Outcome::Failed(None), at(0), None);
    assert_eq!(breaker.open_until(), Some(at(10_000)));
}

#[test]
fn a_half_open_breaker_lets_one_trial_through_at_a_time() {
    let mut breaker = opened();
    let trial = breaker.admit(&TRIP, at(10_000));
    assert_eq!(trial.kind(), AdmissionKind::Trial);
    assert_eq!(trial.until(), Some(at(15_000)));
    assert_eq!(breaker.trial_until(), Some(at(15_000)));
    let held = breaker.admit(&TRIP, at(14_999));
    assert_eq!(held.kind(), AdmissionKind::Trying);
    assert_eq!(held.until(), Some(at(15_000)));
    breaker.settle(&TRIP, trial, Outcome::Answered, at(12_000), None);
    assert_eq!(breaker, Breaker::CLOSED);
}

#[test]
fn a_trial_that_never_settles_holds_the_breaker_no_longer_than_its_lease() {
    let mut breaker = opened();
    let lost = breaker.admit(&TRIP, at(10_000));
    let next = breaker.admit(&TRIP, at(15_000));
    assert_eq!(next.kind(), AdmissionKind::Trial);
    assert_eq!(next.until(), Some(at(20_000)));
    // The lost trial's failure, late, is not the trial's.
    breaker.settle(&TRIP, lost, Outcome::Failed(None), at(16_000), None);
    assert_eq!(breaker.trial_until(), Some(at(20_000)));
    assert_eq!(breaker.trips(), 1);
    breaker.settle(&TRIP, lost, Outcome::Untold, at(16_000), None);
    assert_eq!(breaker.trial_until(), Some(at(20_000)));
}

#[test]
fn a_trial_of_no_time_holds_the_breaker_for_a_millisecond() {
    let trip = Trip {
        trial: Duration::ZERO,
        ..TRIP
    };
    let mut breaker = opened();
    assert_eq!(breaker.admit(&trip, at(10_000)).until(), Some(at(10_001)));
    assert_eq!(
        breaker.admit(&trip, at(10_000)).kind(),
        AdmissionKind::Trying
    );
}

#[test]
fn a_failed_trial_opens_it_for_twice_the_pause_up_to_the_longest() {
    let mut breaker = opened();
    let pauses: Vec<i64> = [10_000, 30_000, 70_000, 110_000]
        .into_iter()
        .map(|now| {
            let trial = breaker.admit(&TRIP, at(now));
            breaker.settle(
                &TRIP,
                trial,
                Outcome::failed_about(&now.to_string()),
                at(now),
                None,
            );
            breaker.open_until().unwrap().as_millisecond() - now
        })
        .collect();
    assert_eq!(pauses, [20_000, 40_000, 40_000, 40_000]);
    assert_eq!(breaker.trips(), 5);
    assert_eq!(breaker.trial_until(), None);
}

#[test]
fn a_jittered_pause_is_moved_by_the_draw() {
    let trip = Trip {
        pause: Backoff {
            jitter: true,
            ..TRIP.pause
        },
        ..TRIP
    };
    let mut breaker = Breaker::CLOSED;
    for draw in [Some(0), Some(32_768)] {
        let admitted = breaker.admit(&trip, at(0));
        breaker.settle(&trip, admitted, Outcome::Failed(None), at(0), draw);
    }
    assert_eq!(breaker.open_until(), Some(at(7_500)));
}

#[test]
fn a_failure_about_the_last_target_is_counted_once() {
    let mut breaker = Breaker::CLOSED;
    for _ in 0..5 {
        asked(&mut breaker, 0, Outcome::failed_about("a"));
    }
    assert_eq!(breaker.failures(), 1);
    assert_eq!(breaker.open_until(), None);
    // A failure about nothing in particular is counted, as each such is.
    asked(&mut breaker, 0, Outcome::Failed(None));
    assert_eq!(breaker.target(), None);
    assert_eq!(breaker.open_until(), Some(at(10_000)));
    let mut unnamed = Breaker::CLOSED;
    asked(&mut unnamed, 0, Outcome::Failed(None));
    asked(&mut unnamed, 0, Outcome::Failed(None));
    assert_eq!(unnamed.open_until(), Some(at(10_000)));
}

#[test]
fn a_trial_failing_about_the_last_target_hands_the_trial_on() {
    let mut breaker = opened();
    let trial = breaker.admit(&TRIP, at(10_000));
    breaker.settle(&TRIP, trial, Outcome::failed_about("b"), at(11_000), None);
    assert_eq!(breaker.trial_until(), None);
    assert_eq!(breaker.trips(), 1);
    assert_eq!(
        breaker.admit(&TRIP, at(11_000)).kind(),
        AdmissionKind::Trial
    );
}

#[test]
fn a_late_failure_while_open_is_passed_over() {
    let mut breaker = Breaker::CLOSED;
    let early = breaker.admit(&TRIP, at(0));
    asked(&mut breaker, 0, Outcome::failed_about("a"));
    asked(&mut breaker, 0, Outcome::failed_about("b"));
    let open = breaker;
    breaker.settle(&TRIP, early, Outcome::failed_about("c"), at(1_000), None);
    assert_eq!(breaker, open);
    // Half-open, with a trial out, the same.
    let trial = breaker.admit(&TRIP, at(10_000));
    let half = breaker;
    breaker.settle(&TRIP, early, Outcome::failed_about("c"), at(10_001), None);
    breaker.settle(&TRIP, early, Outcome::Untold, at(10_001), None);
    assert_eq!(breaker, half);
    breaker.settle(&TRIP, trial, Outcome::Untold, at(10_002), None);
    assert_eq!(breaker.trial_until(), None);
}

#[test]
fn a_late_answer_closes_it() {
    let mut breaker = Breaker::CLOSED;
    let early = breaker.admit(&TRIP, at(0));
    asked(&mut breaker, 0, Outcome::Failed(None));
    asked(&mut breaker, 0, Outcome::Failed(None));
    breaker.settle(&TRIP, early, Outcome::Answered, at(1), None);
    assert_eq!(breaker, Breaker::CLOSED);
}

#[test]
fn a_refused_request_changes_nothing() {
    let mut breaker = opened();
    let refused = breaker.admit(&TRIP, at(1));
    let before = breaker;
    for outcome in [
        Outcome::Answered,
        Outcome::Failed(None),
        Outcome::Throttled(None),
        Outcome::Untold,
    ] {
        breaker.settle(&TRIP, refused, outcome, at(2), None);
        assert_eq!(breaker, before);
    }
}

#[test]
fn an_untold_outcome_says_nothing_of_a_closed_breaker() {
    let mut breaker = Breaker::CLOSED;
    asked(&mut breaker, 0, Outcome::failed_about("a"));
    let before = breaker;
    asked(&mut breaker, 1, Outcome::Untold);
    assert_eq!(breaker, before);
}

#[test]
fn a_rate_limit_that_names_no_time_leaves_it_as_it_is_and_hands_the_trial_on() {
    let mut breaker = Breaker::CLOSED;
    asked(&mut breaker, 0, Outcome::failed_about("a"));
    let before = breaker;
    for none in [Duration::ZERO, Duration::from_micros(999)] {
        asked(&mut breaker, 1, Outcome::Throttled(Some(none)));
        assert_eq!(breaker, before);
    }
    // A millisecond is a wait.
    asked(
        &mut breaker,
        1,
        Outcome::Throttled(Some(Duration::from_millis(1))),
    );
    assert_eq!(breaker.open_until(), Some(at(2)));
    let mut breaker = opened();
    let trial = breaker.admit(&TRIP, at(10_000));
    assert_eq!(trial.kind(), AdmissionKind::Trial);
    let held = breaker;
    breaker.settle(
        &TRIP,
        trial,
        Outcome::Throttled(Some(Duration::ZERO)),
        at(10_000),
        None,
    );
    assert_eq!(breaker.trips(), held.trips());
    assert_eq!(breaker.open_until(), held.open_until());
    assert_eq!(
        breaker.admit(&TRIP, at(10_001)).kind(),
        AdmissionKind::Trial
    );
}

#[test]
fn a_rate_limit_opens_it_at_once_for_the_wait_named_held_to_the_longest() {
    let mut breaker = Breaker::CLOSED;
    asked(
        &mut breaker,
        0,
        Outcome::Throttled(Some(Duration::from_secs(25))),
    );
    assert_eq!(breaker.open_until(), Some(at(25_000)));
    assert_eq!(breaker.trips(), 1);
    assert_eq!(breaker.failures(), 0);
    let mut breaker = Breaker::CLOSED;
    asked(
        &mut breaker,
        0,
        Outcome::Throttled(Some(Duration::from_hours(1))),
    );
    assert_eq!(breaker.open_until(), Some(at(40_000)));
    // Named nothing, it pauses for the next pause.
    let mut breaker = Breaker::CLOSED;
    asked(&mut breaker, 0, Outcome::Throttled(None));
    assert_eq!(breaker.open_until(), Some(at(10_000)));
    asked(&mut breaker, 10_000, Outcome::Throttled(None));
    assert_eq!(breaker.open_until(), Some(at(30_000)));
    // A first pause longer than the longest is the longest.
    let backwards = Trip {
        pause: Backoff {
            longest: Duration::from_secs(1),
            ..TRIP.pause
        },
        ..TRIP
    };
    let mut breaker = Breaker::CLOSED;
    let admitted = breaker.admit(&backwards, at(0));
    breaker.settle(
        &backwards,
        admitted,
        Outcome::Throttled(Some(Duration::from_hours(1))),
        at(0),
        None,
    );
    assert_eq!(breaker.open_until(), Some(at(10_000)));
}

#[test]
fn a_late_rate_limit_extends_the_pause_and_never_cuts_it_short() {
    let mut breaker = Breaker::CLOSED;
    let early = breaker.admit(&TRIP, at(0));
    let earlier = breaker.admit(&TRIP, at(0));
    asked(&mut breaker, 0, Outcome::Failed(None));
    asked(&mut breaker, 0, Outcome::Failed(None));
    let one_second = Outcome::Throttled(Some(Duration::from_secs(1)));
    breaker.settle(&TRIP, early, one_second, at(1_000), None);
    assert_eq!(breaker.open_until(), Some(at(10_000)));
    assert_eq!(breaker.trips(), 1);
    // A trial that is out keeps holding it through a late one.
    let trial = breaker.admit(&TRIP, at(10_000));
    let half_a_minute = Outcome::Throttled(Some(Duration::from_secs(30)));
    breaker.settle(&TRIP, earlier, half_a_minute, at(10_500), None);
    assert_eq!(breaker.open_until(), Some(at(40_500)));
    assert_eq!(breaker.trial_until(), Some(at(15_000)));
    assert_eq!(breaker.trips(), 1);
    // That trial is still the trial, and its failure opens it again, for
    // the second pause, which ends before the one it is in.
    breaker.settle(&TRIP, trial, Outcome::Failed(None), at(11_000), None);
    assert_eq!(breaker.trips(), 2);
    assert_eq!(breaker.open_until(), Some(at(40_500)));
    assert_eq!(breaker.trial_until(), None);
}

#[test]
fn requests_refused_together_for_a_rate_limit_open_it_once() {
    let mut breaker = Breaker::CLOSED;
    let together = [0; 50].map(|now| breaker.admit(&TRIP, at(now)));
    for (admitted, now) in together.into_iter().zip(0..) {
        breaker.settle(&TRIP, admitted, Outcome::Throttled(None), at(now), None);
    }
    // The first opened it, and the rest name no wait to extend it by.
    assert_eq!(breaker.trips(), 1);
    assert_eq!(breaker.open_until(), Some(at(10_000)));
    // The next pause is the second, and not the longest.
    let trial = breaker.admit(&TRIP, at(10_000));
    assert_eq!(trial.kind(), AdmissionKind::Trial);
    breaker.settle(&TRIP, trial, Outcome::Throttled(None), at(10_000), None);
    assert_eq!(breaker.trips(), 2);
    assert_eq!(breaker.open_until(), Some(at(30_000)));
    assert_eq!(breaker.trial_until(), None);
}

#[test]
fn the_trial_that_fails_holds_it_no_longer() {
    let mut breaker = opened();
    let trial = breaker.admit(&TRIP, at(10_000));
    let early = Outcome::Throttled(Some(Duration::from_secs(60)));
    breaker.settle(&TRIP, trial, early, at(10_500), None);
    assert_eq!(breaker.trial_until(), None);
    assert_eq!(breaker.open_until(), Some(at(50_500)));
}

#[test]
fn every_instant_is_held_to_the_latest_a_breaker_holds() {
    let most = MOST_INSTANT_MS;
    let longest = Trip {
        failures: 1,
        pause: Backoff::new(Duration::MAX, Duration::MAX),
        trial: Duration::MAX,
    };
    let mut breaker = Breaker::CLOSED;
    let admitted = breaker.admit(&longest, Timestamp::MAX);
    breaker.settle(
        &longest,
        admitted,
        Outcome::Failed(None),
        Timestamp::MAX,
        None,
    );
    assert_eq!(breaker.open_until, Some(most));
    assert_eq!(breaker.open_until(), Some(LATEST));
    // The last whole millisecond, written as every language writes it.
    assert_eq!(LATEST.to_string(), "9999-12-30T22:00:00.999Z");
    assert_eq!(LATEST.as_millisecond(), 253_402_207_200_999);
    assert_eq!(breaker.open_until_ms(), Some(most));
    assert_eq!(breaker.trial_until_ms(), None);
    let refused = breaker.admit(&longest, Timestamp::MAX);
    assert_eq!(refused.kind(), AdmissionKind::Open);
    assert_eq!(refused.until(), Some(LATEST));
    assert_eq!(refused.until_ms(), Some(most));
    let kept = Breaker {
        open_until: Some(0),
        ..breaker
    };
    let mut kept = kept;
    let trial = kept.admit(&longest, Timestamp::MAX);
    assert_eq!(kept.trial_until, Some(most));
    assert_eq!(trial.until(), Some(LATEST));
    assert_eq!(trial.until_ms(), Some(most));
    assert_eq!(kept.trial_until(), Some(LATEST));
    assert_eq!(kept.trial_until_ms(), Some(most));
    // A time before 1970 is 1970.
    assert_eq!(instant_ms(at(-5)), 0);
    assert!(instant_ms(Timestamp::MAX) < MOST_INSTANT_MS);
    assert_eq!(at_ms(u64::MAX), LATEST);
    assert_eq!(at_ms(MOST_INSTANT_MS), LATEST);
}

#[test]
fn a_breaker_is_kept_as_the_same_json_in_every_language() {
    let mut breaker = opened();
    breaker.admit(&TRIP, at(10_000));
    let kept = serde_json::to_value(breaker).unwrap();
    assert_eq!(
        kept,
        serde_json::json!({
            "failures": 2,
            "trips": 1,
            "open_until_ms": 10_000,
            "trial_until_ms": 15_000,
            "target": Target::of("b").get(),
        })
    );
    assert_eq!(serde_json::from_value::<Breaker>(kept).unwrap(), breaker);
    let closed = serde_json::to_value(Breaker::CLOSED).unwrap();
    assert_eq!(
        closed,
        serde_json::json!({ "failures": 0, "trips": 0, "open_until_ms": null, "trial_until_ms": null, "target": null })
    );
}

#[test]
fn a_kept_breaker_out_of_range_is_refused() {
    for (kept, said) in [
        (
            r#"{"failures":0,"trips":0,"open_until_ms":9007199254740992,"trial_until_ms":null,"target":null}"#,
            "9007199254740992 milliseconds since 1970 is later than a breaker holds, 9007199254740991",
        ),
        (
            r#"{"failures":0,"trips":0,"open_until_ms":null,"trial_until_ms":9007199254740992,"target":null}"#,
            "later than a breaker holds",
        ),
        (
            r#"{"failures":-1,"trips":0,"open_until_ms":null,"trial_until_ms":null,"target":null}"#,
            "invalid value",
        ),
        (
            r#"{"failures":0,"trips":0,"open_until_ms":null,"trial_until_ms":null,"target":null,"more":1}"#,
            "unknown field",
        ),
        (r#"{"trips":0}"#, "missing field"),
        (
            "[0,0,null,null,null]",
            "invalid type: sequence, expected a breaker as it is kept, an object",
        ),
    ] {
        let refused = serde_json::from_str::<Breaker>(kept)
            .unwrap_err()
            .to_string();
        assert!(refused.contains(said), "{refused}");
    }
    let lenient = r#"{"failures":3,"trips":0}"#;
    assert_eq!(
        serde_json::from_str::<Breaker>(lenient).unwrap().failures(),
        3
    );
}

#[test]
fn every_kind_and_outcome_has_its_name() {
    let kinds = AdmissionKind::ALL.map(AdmissionKind::name);
    assert_eq!(kinds, ["closed", "trial", "open", "trying"]);
    let outcomes = [
        Outcome::Answered,
        Outcome::failed_about("a"),
        Outcome::Throttled(Some(Duration::ZERO)),
        Outcome::Untold,
    ]
    .map(Outcome::name);
    assert_eq!(outcomes, ["answered", "failed", "throttled", "untold"]);
    assert_eq!(
        Later(1).to_string(),
        "1 milliseconds since 1970 is later than a breaker holds, 9007199254740991"
    );
}

#[test]
fn a_half_open_breaker_never_holds_two_trials_at_once() {
    // Many runs of requests let through and answered in any order, at
    // times that only go forward, some never answered at all: no trial is
    // let through while another's hold has not run out, unless the breaker
    // closed in between.
    let mut seeded = Seeded::new(0x0b4e_a4e2);
    let targets = ["a", "b", "c"];
    let mut tried = 0;
    for _ in 0..500 {
        let mut breaker = Breaker::CLOSED;
        let mut now: i64 = 1_800_000_000_000;
        let mut out: Vec<Admission> = Vec::new();
        let mut trials: Vec<Admission> = Vec::new();
        for _ in 0..200 {
            now += i64::try_from(seeded.below(8_000)).unwrap();
            if seeded.below(2) == 0 || out.is_empty() {
                // Through a store and back, as a breaker shared is.
                let kept = serde_json::to_string(&breaker).unwrap();
                breaker = serde_json::from_str(&kept).unwrap();
                let admission = breaker.admit(&TRIP, at(now));
                if admission.kind() == AdmissionKind::Trial {
                    let held = trials.iter().find(|trial| trial.until().unwrap() > at(now));
                    assert_eq!(held, None, "two trials at {now}: {breaker:?}");
                    trials.push(admission);
                    tried += 1;
                }
                if admission.admitted() {
                    out.push(admission);
                }
                continue;
            }
            let admission = out.swap_remove(seeded.below(out.len()));
            trials.retain(|trial| *trial != admission);
            let outcome = match seeded.below(6) {
                0 => Outcome::Answered,
                1 => Outcome::Untold,
                2 => {
                    let named = u64::try_from(seeded.below(50_000)).unwrap();
                    Outcome::Throttled(Some(Duration::from_millis(named)))
                }
                // Never answered: a trial's hold runs out.
                3 => continue,
                _ => Outcome::failed_about(targets[seeded.below(targets.len())]),
            };
            let draw = u16::try_from(seeded.below(65_536)).ok();
            breaker.settle(&TRIP, admission, outcome, at(now), draw);
            if breaker.open_until().is_none() {
                trials.clear();
            }
        }
    }
    assert!(tried > 1_000, "the runs let {tried} trials through");
}

#[test]
fn time_that_goes_back_neither_closes_nor_panics() {
    let mut breaker = opened();
    assert_eq!(breaker.admit(&TRIP, at(-1)).kind(), AdmissionKind::Open);
    let trial = breaker.admit(&TRIP, at(10_000));
    breaker.settle(&TRIP, trial, Outcome::Failed(None), at(0), None);
    assert_eq!(breaker.open_until(), Some(at(20_000)));
}

#[test]
fn the_standard_trip_is_five_failures_half_a_minute_to_half_an_hour_and_a_minute() {
    assert_eq!(Trip::default(), Trip::STANDARD);
    assert_eq!(
        Trip::STANDARD,
        Trip {
            failures: 5,
            pause: Backoff {
                first: Duration::from_secs(30),
                longest: Duration::from_mins(30),
                jitter: true,
            },
            trial: Duration::from_mins(1),
        }
    );
}

#[test]
fn each_instant_is_told_in_milliseconds_as_it_is_kept() {
    let mut breaker = Breaker::CLOSED;
    let closed = breaker.admit(&TRIP, at(0));
    assert_eq!(closed.until_ms(), None);
    assert_eq!(breaker.open_until_ms(), None);
    assert_eq!(breaker.trial_until_ms(), None);
    let mut breaker = opened();
    assert_eq!(breaker.open_until_ms(), Some(10_000));
    let refused = breaker.admit(&TRIP, at(5_000));
    assert_eq!(refused.until_ms(), Some(10_000));
    let trial = breaker.admit(&TRIP, at(10_000));
    assert_eq!(trial.until_ms(), Some(15_000));
    assert_eq!(breaker.trial_until_ms(), Some(15_000));
    let trying = breaker.admit(&TRIP, at(11_000));
    assert_eq!(trying.kind(), AdmissionKind::Trying);
    assert_eq!(trying.until_ms(), Some(15_000));
}
