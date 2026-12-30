use http::header::{LOCATION, SET_COOKIE};
use http::{HeaderMap, StatusCode};
use lunarlight_moth::App;
use lunarlight_signin::Provider;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};

use super::*;
use crate::testing::{bearing, body, get, getting};

#[test]
fn a_redirect_answers_see_other_and_sets_the_sign_in_s_cookie() {
    let client = lunarlight_oauth::Client::public("notes");
    let provider = Provider::new(
        client,
        "https://id.example/authorize",
        "https://id.example/token",
        "https://notes.example/signed-in",
    );
    let begin = move || {
        let provider = provider.clone();
        async move {
            let (kv, clock, random) = (
                FakeKv::default(),
                StoppedClock::default(),
                FakeRandom::seeded(1),
            );
            let begun = provider.begin(&kv, &random, &clock, None).await?;
            Ok::<_, AuthRefusal>(Redirect::from(begun))
        }
    };
    let app = App::new(()).get("/sign-in", begin).unwrap();
    let sent = get(&app, "/sign-in", HeaderMap::new());
    assert_eq!(sent.status(), StatusCode::SEE_OTHER);
    let location = sent.headers()[LOCATION].to_str().unwrap();
    assert!(
        location.starts_with("https://id.example/authorize?"),
        "{location}"
    );
    let cookie = sent.headers()[SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with("__Host-sign-in="), "{cookie}");
}

#[test]
fn a_handler_takes_the_browsers_answer_and_shows_none_of_it() {
    const BACK: &str = "/signed-in?code=code-1&state=s";
    let request = getting(BACK, bearing("Bearer a"));
    let expected = lunarlight_signin::Callback::new(request.uri(), request.headers());
    let app = App::new(())
        .get("/signed-in", move |callback: Callback| {
            let same = *callback == expected;
            async move { format!("{callback:?} {same}") }
        })
        .unwrap();
    assert_eq!(
        body(&get(&app, BACK, bearing("Bearer a"))),
        "Callback(Callback { .. }) true"
    );
    assert_eq!(
        body(&get(
            &app,
            "/signed-in?code=code-2&state=s",
            bearing("Bearer a")
        )),
        "Callback(Callback { .. }) false"
    );
    assert_eq!(
        body(&get(&app, BACK, HeaderMap::new())),
        "Callback(Callback { .. }) false"
    );
}
