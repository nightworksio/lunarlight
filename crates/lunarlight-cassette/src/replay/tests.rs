use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lunarlight_http::Method;
use lunarlight_testkit::answered;

use super::*;
use crate::Limits;
use crate::testing;

const NOTES: &str = "https://api.example/notes";

fn replay() -> Replay {
    let file = include_str!("../../tests/recording/notes.cassette");
    Replay::new(Cassette::from_json(file, Limits::new()).unwrap())
}

fn asked(replay: &Replay, method: Method) -> Result<Response, HttpError> {
    answered(replay.send(Request::new(method, NOTES.into()))).unwrap()
}

#[test]
fn a_stray_the_test_lets_be_refused_does_not_fail_it() {
    let replay = replay().repeating().strays_answered();
    let refused = asked(&replay, Method::Delete).unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(replay.finish(), Ok(()));
}

#[test]
fn an_exchange_not_asked_for_still_fails_a_replay_that_answers_strays() {
    let replay = replay().strays_answered();
    asked(&replay, Method::Delete).unwrap_err();
    asked(&replay, Method::Get).unwrap();
    let strayed = replay.finish().unwrap_err();
    assert_eq!(strayed.unmatched(), [] as [String; 0]);
    assert_eq!(
        strayed.unused(),
        [(1, "GET https://api.example/notes".to_owned())]
    );
}

#[test]
fn a_stray_fails_a_replay_that_does_not_answer_strays() {
    let replay = replay().repeating();
    asked(&replay, Method::Delete).unwrap_err();
    let strayed = replay.finish().unwrap_err();
    assert_eq!(strayed.unmatched(), ["DELETE https://api.example/notes"]);
}

/// A replay of three exchanges of one request, and how many bodies it
/// compared.
fn counted() -> (Replay, Arc<AtomicUsize>) {
    let one = |body: &str| testing::exchange(testing::asked(NOTES), testing::answered(200, body));
    let compared = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&compared);
    let counting = Matching::default().body(move |_, _| {
        count.fetch_add(1, Ordering::Relaxed);
        true
    });
    let cassette = testing::cassette(vec![one("1"), one("2"), one("3")]);
    (Replay::new(cassette).matching(counting), compared)
}

#[test]
fn an_exchange_that_answered_is_not_compared_again() {
    let (replay, compared) = counted();
    for body in ["1", "2", "3"] {
        let answer = asked(&replay, Method::Get).unwrap();
        assert_eq!(answer.body.as_deref(), Some(body.as_bytes()));
    }
    assert_eq!(compared.load(Ordering::Relaxed), 3);
    asked(&replay, Method::Get).unwrap_err();
    assert_eq!(compared.load(Ordering::Relaxed), 3);
}

#[test]
fn the_last_exchange_that_matches_is_the_first_looked_at_once_all_answered() {
    let (replay, compared) = counted();
    let replay = replay.repeating();
    for body in ["1", "2", "3", "3", "3"] {
        let answer = asked(&replay, Method::Get).unwrap();
        assert_eq!(answer.body.as_deref(), Some(body.as_bytes()));
    }
    assert_eq!(compared.load(Ordering::Relaxed), 5);
}
