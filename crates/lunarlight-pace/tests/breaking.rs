//! A breaker kept in a store that fails: what `Held`, which keeps it in
//! memory, never does. The store's fake is testkit's, which implements the
//! port of this crate as its tests see it, so these are not unit tests.

#[cfg(test)]
mod breaking {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_backoff::AdmissionKind;
    use lunarlight_http::{Headers, Http, Method, Request, Response, UnansweredKind};
    use lunarlight_pace::{Backoff, Breaker, Breaking, BreakingError, KeptError, Outcome, Trip};
    use lunarlight_testkit::{FakeKept, ScriptedHttp, StoppedClock, answered};

    const NOTES: &str = "https://api.example/notes";

    /// Two failures, a pause of 10 s doubling to 40 s, not jittered, and a
    /// trial held for 5 s.
    const TRIP: Trip = Trip {
        failures: 2,
        pause: Backoff::new(Duration::from_secs(10), Duration::from_secs(40)),
        trial: Duration::from_secs(5),
    };

    fn get() -> Request {
        Request::new(Method::Get, NOTES.into())
    }

    /// A client that answers the notes with each of `statuses` in turn.
    fn answering(statuses: &[u16]) -> ScriptedHttp {
        statuses
            .iter()
            .fold(ScriptedHttp::default(), |http, status| {
                http.answering(
                    Method::Get,
                    NOTES,
                    Response::new(*status, Headers::new(), ""),
                )
            })
    }

    /// A breaker that opened at 1970 for 10 s, so half-open from then on.
    fn half_open() -> Breaker {
        let mut breaker = Breaker::CLOSED;
        let at = Timestamp::UNIX_EPOCH;
        for _ in 0..2 {
            let admitted = breaker.admit(&TRIP, at);
            breaker.settle(&TRIP, admitted, Outcome::Failed(None), at, None);
        }
        breaker
    }

    #[test]
    fn a_store_that_cannot_be_read_refuses_every_request() {
        let http = ScriptedHttp::default();
        let clock = StoppedClock::default();
        let kept = FakeKept::default();
        kept.fail_reads(KeptError::new(
            "postgres://keeper:hunter2@db.example/breakers is down",
        ));
        let breaking = Breaking::new(&http, &clock, &kept, TRIP);
        for _ in 0..2 {
            let refused = answered(breaking.send(get())).unwrap().unwrap_err();
            assert_eq!(refused.unanswered(), UnansweredKind::Refused);
            let reason = refused.reason();
            assert!(
                reason.starts_with("the breaker's state could not be kept: "),
                "{reason}"
            );
            assert!(!reason.contains("hunter2"), "{reason}");
        }
        let tripped = answered(breaking.admit()).unwrap().unwrap_err();
        assert_eq!(tripped.kind(), "unkept");
        assert!(matches!(tripped, BreakingError::Unkept(_)));
        // Nothing was sent.
        http.finish().unwrap();
    }

    #[test]
    fn a_trial_whose_hold_is_lost_to_another_is_asked_again() {
        let http = ScriptedHttp::default();
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH + Duration::from_secs(60));
        let kept = FakeKept::new(half_open());
        // Another closes the breaker before this trial's hold lands: read
        // again, the request goes as one through a closed breaker, which
        // writes nothing.
        kept.lose(1, Breaker::CLOSED);
        let breaking = Breaking::new(&http, &clock, &kept, TRIP);
        let admitted = answered(breaking.admit()).unwrap().unwrap();
        assert_eq!(admitted.kind(), AdmissionKind::Closed);
        assert_eq!(kept.writes(), 1);
        assert_eq!(kept.breaker(), Breaker::CLOSED);
        // Nothing was sent.
        http.finish().unwrap();
    }

    #[test]
    fn a_store_that_loses_every_change_refuses_the_request() {
        let http = ScriptedHttp::default();
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH + Duration::from_secs(60));
        let kept = FakeKept::new(half_open());
        kept.lose(usize::MAX, half_open());
        let breaking = Breaking::new(&http, &clock, &kept, TRIP);
        let tripped = answered(breaking.admit()).unwrap().unwrap_err();
        assert_eq!(
            tripped.to_string(),
            "the breaker's state could not be kept: the breaker was changed by another each of the 8 times it was read"
        );
        assert_eq!(kept.writes(), 8);
        let refused = answered(breaking.send(get())).unwrap().unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        http.finish().unwrap();
    }

    #[test]
    fn a_trial_given_up_is_settled_in_the_one_change_of_the_next_admission() {
        let http = ScriptedHttp::default().silent(Method::Get, NOTES);
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH + Duration::from_secs(60));
        let kept = FakeKept::new(half_open());
        let breaking = Breaking::new(&http, &clock, &kept, TRIP);
        assert!(lunarlight_port::poll_once(breaking.send(get())).is_pending());
        assert_eq!(kept.writes(), 1);
        // A store that loses the change leaves the trial to be settled by
        // the admission after it.
        clock.advance(Duration::from_secs(1));
        kept.lose(8, kept.breaker());
        let tripped = answered(breaking.admit()).unwrap().unwrap_err();
        assert_eq!(tripped.kind(), "unkept");
        assert_eq!(kept.writes(), 9);
        let admitted = answered(breaking.admit()).unwrap().unwrap();
        assert_eq!(admitted.kind(), AdmissionKind::Trial);
        assert_eq!(kept.writes(), 10);
        http.finish().unwrap();
    }

    #[test]
    fn a_store_that_fails_after_the_request_went_leaves_the_answer() {
        let http = answering(&[503, 503, 200]);
        let clock = StoppedClock::default();
        let kept = FakeKept::default();
        kept.fail_writes(KeptError::new("the store is read-only"));
        let breaking = Breaking::new(&http, &clock, &kept, TRIP);
        // Each failure is lost, and each answer is still the answer: the
        // breaker never opens, and the next request goes.
        for status in [503, 503, 200] {
            let answer = answered(breaking.send(get())).unwrap();
            assert_eq!(answer.map(|response| response.status), Ok(status));
        }
        let settled = answered(breaking.settle(
            answered(breaking.admit()).unwrap().unwrap(),
            Outcome::Failed(None),
        ))
        .unwrap();
        assert_eq!(settled.unwrap_err().to_string(), "the store is read-only");
        assert_eq!(kept.breaker(), Breaker::CLOSED);
        http.finish().unwrap();
    }
}
