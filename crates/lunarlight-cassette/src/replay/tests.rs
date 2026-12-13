use lunarlight_http::Method;
use lunarlight_testkit::answered;

use super::*;
use crate::Limits;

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
