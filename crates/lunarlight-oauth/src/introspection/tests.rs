use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered, sendable as sent_between_threads};

use super::*;

const ENDPOINT: &str = "https://id.example/introspect";

fn client() -> Client {
    Client::post("notes-api", Secret::named("CLIENT_SECRET", "s3cr3t"))
}

fn api() -> Introspector {
    Introspector::new(ENDPOINT, client()).unwrap()
}

/// An issuer that gives each of `answers` once, in their order.
fn answering(answers: &[&str]) -> ScriptedHttp {
    answers
        .iter()
        .fold(ScriptedHttp::default(), |http, answer| {
            let response = Response::new(200, Headers::new(), *answer);
            http.answering(Method::Post, ENDPOINT, response)
        })
}

fn clock(second: i64) -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(second).unwrap())
}

fn check(
    api: &Introspector,
    http: &ScriptedHttp,
    clock: &StoppedClock,
    presented: &str,
) -> Result<AccessToken, AccessTokenError> {
    answered(sent_between_threads(api.check(http, clock, presented))).unwrap()
}

/// What `api` makes of a token its issuer answers `answer` for at 1500.
fn made(api: &Introspector, answer: &str) -> Result<AccessToken, AccessTokenError> {
    let http = answering(&[answer]);
    let made = check(api, &http, &clock(1_500), "opaque");
    http.finish().unwrap();
    made
}

/// Why it could not be checked.
fn unchecked(refused: &AccessTokenError) -> Option<Reason> {
    refused.unchecked().map(Error::reason)
}

#[test]
fn a_token_is_asked_after_as_the_client() {
    let http = answering(&[r#"{"active":true,"sub":"u1"}"#]);
    let says = check(&api(), &http, &clock(0), "a+b").unwrap();
    assert_eq!(says.subject(), Some("u1"));
    let sent = http.sent();
    let [request] = sent.as_slice() else {
        panic!("one request is sent");
    };
    assert_eq!(
        String::from_utf8(request.body.clone()).unwrap(),
        "token=a%2Bb&token_type_hint=access_token&client_id=notes-api&client_secret=s3cr3t"
    );
    assert_eq!(request.most, Some(crate::MOST_ANSWER_BYTES));
    http.finish().unwrap();
}

#[test]
fn a_token_is_taken_only_where_its_issuer_says_it_is_active() {
    assert!(made(&api(), r#"{"active":true}"#).is_ok());
    assert_eq!(
        made(&api(), r#"{"active":false}"#),
        Err(AccessTokenError::Inactive)
    );
    for unwritten in ["{}", r#"{"active":"true"}"#, r#"{"active":null}"#, "[]", ""] {
        let refused = made(&api(), unwritten).unwrap_err();
        assert_eq!(unchecked(&refused), Some(Reason::Malformed), "{unwritten}");
    }
    let shaped = made(&api(), r#"{"active":true,"sub":1}"#).unwrap_err();
    assert_eq!(unchecked(&shaped), Some(Reason::Malformed));
}

#[test]
fn that_it_is_active_is_not_enough_where_an_issuer_or_an_audience_is_named() {
    let of = || api().issuer("https://id.example");
    let good = r#"{"active":true,"iss":"https://id.example"}"#;
    assert!(made(&of(), good).is_ok());
    for answer in [
        r#"{"active":true}"#,
        r#"{"active":true,"iss":"https://id.example/"}"#,
    ] {
        assert_eq!(
            made(&of(), answer),
            Err(AccessTokenError::Issuer),
            "{answer}"
        );
    }
    let meant = || api().audience("https://api.example").audience("notes");
    for answer in [
        r#"{"active":true,"aud":"https://api.example"}"#,
        r#"{"active":true,"aud":["other","notes"]}"#,
    ] {
        assert!(made(&meant(), answer).is_ok(), "{answer}");
    }
    for answer in [r#"{"active":true}"#, r#"{"active":true,"aud":"other"}"#] {
        assert_eq!(
            made(&meant(), answer),
            Err(AccessTokenError::Audience),
            "{answer}"
        );
    }
}

#[test]
fn only_a_bearer_token_is_taken_as_one() {
    for (kind, refused) in [
        (r#""token_type":"bEaReR""#, None),
        (r#""token_type":"DPoP""#, Some(AccessTokenError::Bound)),
        (
            r#""token_type":"refresh_token""#,
            Some(AccessTokenError::Type),
        ),
        (r#""cnf":{"x5t#S256":"a"}"#, Some(AccessTokenError::Bound)),
    ] {
        let answer = format!(r#"{{"active":true,{kind}}}"#);
        assert_eq!(made(&api(), &answer).err(), refused, "{kind}");
    }
    let refused = made(&api(), r#"{"active":true,"token_type":1}"#).unwrap_err();
    assert_eq!(unchecked(&refused), Some(Reason::Malformed));
}

#[test]
fn the_times_an_answer_says_are_held_to() {
    let ended = r#"{"active":true,"exp":1440}"#;
    assert_eq!(made(&api(), ended), Err(AccessTokenError::Expired));
    assert!(made(&api().leeway(Duration::from_secs(61)), ended).is_ok());
    assert!(made(&api(), r#"{"active":true,"exp":1441}"#).is_ok());
    let early = r#"{"active":true,"nbf":1561}"#;
    assert_eq!(made(&api(), early), Err(AccessTokenError::NotYet));
}

#[test]
fn what_is_no_bearer_token_is_asked_of_nobody() {
    let http = ScriptedHttp::default();
    let long = "a".repeat(MOST_COMPACT_BYTES + 1);
    for presented in ["", "a b", "a\nb", "é", long.as_str()] {
        let refused = check(&api(), &http, &clock(0), presented);
        assert_eq!(
            refused,
            Err(AccessTokenError::Malformed),
            "{}",
            presented.len()
        );
    }
    http.finish().unwrap();
    let http = answering(&[r#"{"active":true}"#]);
    assert!(check(&api(), &http, &clock(0), &long[1..]).is_ok());
    http.finish().unwrap();
}

#[test]
fn an_answer_is_kept_for_thirty_seconds_unless_it_is_set() {
    for (api, lasts) in [
        (api(), 30),
        (api().keep(Duration::from_secs(5)), 5),
        (api().keep(Duration::from_mins(6)), 300),
    ] {
        let http = answering(&[r#"{"active":true}"#; 2]);
        let clock = clock(1_000);
        assert!(check(&api, &http, &clock, "opaque").is_ok());
        clock.advance(Duration::from_secs(lasts - 1));
        assert!(check(&api, &http, &clock, "opaque").is_ok());
        assert_eq!(http.sent().len(), 1, "{lasts}");
        clock.advance(Duration::from_secs(1));
        assert!(check(&api, &http, &clock, "opaque").is_ok());
        http.finish().unwrap();
    }
}

#[test]
fn an_answer_is_never_kept_past_the_tokens_expiry() {
    let http = answering(&[r#"{"active":true,"exp":1010}"#, r#"{"active":false}"#]);
    let (api, clock) = (api(), clock(1_000));
    assert!(check(&api, &http, &clock, "opaque").is_ok());
    clock.advance(Duration::from_secs(9));
    assert!(check(&api, &http, &clock, "opaque").is_ok());
    clock.advance(Duration::from_secs(1));
    assert_eq!(
        check(&api, &http, &clock, "opaque"),
        Err(AccessTokenError::Inactive)
    );
    http.finish().unwrap();
    // One that expired and is taken by the leeway is not kept at all.
    let http = answering(&[r#"{"active":true,"exp":990}"#; 2]);
    let clock = StoppedClock::at(Timestamp::from_second(1_000).unwrap());
    for _ in 0..2 {
        assert!(check(&api, &http, &clock, "late").is_ok());
    }
    http.finish().unwrap();
}

#[test]
fn an_answer_and_a_refusal_are_each_kept_for_their_own_token() {
    let http = answering(&[
        r#"{"active":true,"sub":"one"}"#,
        r#"{"active":true,"sub":"two"}"#,
        r#"{"active":false}"#,
        r#"{"active":true,"sub":"three"}"#,
    ]);
    let (api, clock) = (api(), clock(0));
    let subject = |token: &str| {
        check(&api, &http, &clock, token)
            .map(|says| says.subject().unwrap_or_default().to_owned())
            .map_err(|refused| refused.kind())
    };
    assert_eq!(subject("a"), Ok("one".to_owned()));
    assert_eq!(subject("b"), Ok("two".to_owned()));
    assert_eq!(subject("a"), Ok("one".to_owned()));
    assert_eq!(subject("c"), Err("inactive"));
    assert_eq!(subject("c"), Err("inactive"));
    assert_eq!(subject("d"), Ok("three".to_owned()));
    http.finish().unwrap();
}

/// That the issuer of `api` is asked `times` in all after a token it answers
/// `answer` for, where the token is looked at again `after` seconds.
#[track_caller]
fn asked(times: usize, api: &Introspector, answer: &str, after: u64) {
    let http = answering(&vec![answer; times]);
    let clock = clock(1_000);
    let first = check(api, &http, &clock, "opaque");
    clock.advance(Duration::from_secs(after));
    let again = check(api, &http, &clock, "opaque");
    assert_eq!(again, first, "{answer}");
    http.finish().unwrap();
}

#[test]
fn a_refusal_is_kept_for_ten_seconds_and_no_longer_than_an_answer_is() {
    let inactive = r#"{"active":false}"#;
    asked(1, &api(), inactive, 9);
    asked(2, &api(), inactive, 10);
    let brief = || api().keep(Duration::from_secs(5));
    asked(1, &brief(), inactive, 4);
    asked(2, &brief(), inactive, 5);
    asked(2, &api().keep(Duration::ZERO), inactive, 0);
    let told = |seconds| api().keep_refused(Duration::from_secs(seconds));
    asked(1, &told(3), inactive, 2);
    asked(2, &told(3), inactive, 3);
    asked(2, &told(60), inactive, 10);
    // With none, what refuses is asked after each time, and what serves is kept.
    asked(2, &told(0), inactive, 0);
    asked(1, &told(0), r#"{"active":true}"#, 29);
}

#[test]
fn only_a_refusal_that_stays_one_is_kept() {
    let named = || api().issuer("https://id.example").audience("notes");
    for (times, answer) in [
        (1, r#"{"active":true,"token_type":"DPoP"}"#),
        (1, r#"{"active":true,"token_type":"refresh_token"}"#),
        (1, r#"{"active":true}"#),
        (1, r#"{"active":true,"iss":"https://id.example"}"#),
        (
            1,
            r#"{"active":true,"iss":"https://id.example","aud":"notes","exp":900}"#,
        ),
        (
            2,
            r#"{"active":true,"iss":"https://id.example","aud":"notes","nbf":1100}"#,
        ),
        (2, r#"{"active":"no"}"#),
    ] {
        asked(times, &named(), answer, 1);
    }
}

#[test]
fn whoever_makes_tokens_up_pushes_out_refusals_alone() {
    let mut answers = vec![r#"{"active":true}"#];
    answers.resize(Introspector::MOST_REFUSED + 3, r#"{"active":false}"#);
    let http = answering(&answers);
    let (api, clock) = (api(), clock(0));
    let ask = |token: &str| check(&api, &http, &clock, token).is_ok();
    assert!(ask("good"));
    assert!(!ask("first"));
    clock.advance(Duration::from_secs(1));
    for token in 0..Introspector::MOST_REFUSED {
        assert!(!ask(&format!("t{token}")));
    }
    assert_eq!(api.refused.locked().len(), Introspector::MOST_REFUSED);
    assert!(ask("good"));
    assert!(!ask("t0"));
    assert_eq!(http.sent().len(), Introspector::MOST_REFUSED + 2);
    assert!(
        !ask("first"),
        "the oldest was let go of, and is asked again"
    );
    http.finish().unwrap();
}

#[test]
fn a_token_that_does_not_start_as_the_issuers_do_is_asked_of_nobody() {
    let api = || api().prefix("nwt_").prefix("old-");
    let http = ScriptedHttp::default();
    for presented in ["opaque", "nwt", "NWT_a", "a-nwt_b"] {
        let refused = check(&api(), &http, &clock(0), presented);
        assert_eq!(refused, Err(AccessTokenError::Malformed), "{presented}");
    }
    http.finish().unwrap();
    let http = answering(&[r#"{"active":true}"#; 2]);
    for presented in ["nwt_a", "old-b"] {
        assert!(check(&api(), &http, &clock(0), presented).is_ok());
    }
    http.finish().unwrap();
}

#[test]
fn the_oldest_answer_is_let_go_of_where_as_many_are_kept_as_may_be() {
    let answers = vec![r#"{"active":true}"#; Introspector::MOST_KEPT + 4];
    let http = answering(&answers);
    let (api, clock) = (api(), clock(0));
    let ask = |token: usize| assert!(check(&api, &http, &clock, &format!("t{token}")).is_ok());
    ask(0);
    clock.advance(Duration::from_secs(1));
    ask(1);
    clock.advance(Duration::from_secs(1));
    for token in 2..Introspector::MOST_KEPT {
        ask(token);
    }
    assert_eq!(http.sent().len(), Introspector::MOST_KEPT);
    // The second is due and is asked again, and pushes out no other.
    clock.advance(Duration::from_secs(29));
    ask(1);
    ask(2);
    assert_eq!(api.kept.locked().len(), Introspector::MOST_KEPT);
    assert_eq!(http.sent().len(), Introspector::MOST_KEPT + 1);
    // One more pushes out the first, which is the oldest, and no other.
    ask(Introspector::MOST_KEPT);
    ask(Introspector::MOST_KEPT);
    ask(1);
    ask(2);
    assert_eq!(api.kept.locked().len(), Introspector::MOST_KEPT);
    assert_eq!(http.sent().len(), Introspector::MOST_KEPT + 2);
    ask(0);
    assert_eq!(http.sent().len(), Introspector::MOST_KEPT + 3);
    ask(Introspector::MOST_KEPT + 1);
    http.finish().unwrap();
}

#[test]
fn an_issuer_that_does_not_answer_says_nothing_of_the_token() {
    let http = ScriptedHttp::default()
        .failing(Method::Post, ENDPOINT, UnansweredKind::TimedOut)
        .answering(
            Method::Post,
            ENDPOINT,
            Response::new(401, Headers::new(), r#"{"error":"invalid_client"}"#),
        );
    let (api, clock) = (api(), clock(0));
    let refused = check(&api, &http, &clock, "opaque").unwrap_err();
    assert_eq!(unchecked(&refused), Some(Reason::Unanswered));
    let refused = check(&api, &http, &clock, "opaque").unwrap_err();
    let error = refused.unchecked().unwrap();
    assert_eq!(
        (error.reason(), error.code()),
        (Reason::Refused, Some("invalid_client"))
    );
    http.finish().unwrap();
}

#[test]
fn an_endpoint_is_one_a_credential_may_be_sent_to() {
    let plain = "http://id.example/introspect";
    assert_eq!(
        Introspector::new(plain, client()).unwrap_err().reason(),
        Reason::Url
    );
    assert!(Introspector::new_allowing_http("ftp://id.example", client()).is_err());
    let http = ScriptedHttp::default().answering(
        Method::Post,
        plain,
        Response::new(200, Headers::new(), r#"{"active":true}"#),
    );
    let allowed = Introspector::new_allowing_http(plain, client()).unwrap();
    assert!(check(&allowed, &http, &clock(0), "opaque").is_ok());
    http.finish().unwrap();
    // A credential that cannot be sent leaves the token unchecked.
    let empty = Client::post("notes-api", Secret::new(String::new()));
    let unproven = Introspector::new(ENDPOINT, empty).unwrap();
    let http = ScriptedHttp::default();
    let refused = check(&unproven, &http, &clock(0), "opaque").unwrap_err();
    assert_eq!(unchecked(&refused), Some(Reason::Setting));
    http.finish().unwrap();
}

#[test]
fn it_is_shown_with_no_credential_and_nothing_it_was_answered() {
    let api = api().audience("notes").issuer("https://id.example");
    let answer = r#"{"active":true,"sub":"u1","aud":"notes","iss":"https://id.example"}"#;
    assert!(made(&api, answer).is_ok());
    let shown = format!("{api:?}");
    assert!(shown.contains(ENDPOINT), "{shown}");
    assert!(shown.contains("kept: 1, refused: 0"), "{shown}");
    let given = Introspector::new("https://id.example/introspect?key=given", client()).unwrap();
    let given = format!("{given:?}");
    assert!(given.contains(r#"introspect?[REDACTED]""#), "{given}");
    assert!(!given.contains("key="), "{given}");
    for hidden in ["s3cr3t", "u1", "opaque"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
}
