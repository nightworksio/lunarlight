use lunarlight_testkit::FakeRandom;

use super::*;
use crate::App;
use crate::testing::{answered, kind, unwired};

/// `app` with a page that takes the nonce.
fn paged(app: App<()>) -> App<()> {
    app.get("/", |_: Nonce| async { "page" }).unwrap()
}

/// What `app` answers a page that takes the nonce, its kind and its status.
fn refused(app: App<()>) -> (String, u16) {
    let request = http::Request::get("/").body(Vec::new()).unwrap();
    let answer = answered(&paged(app), request);
    let policy = &answer.headers()["content-security-policy"];
    assert!(!policy.to_str().unwrap().contains("nonce"));
    (kind(&answer), answer.status().as_u16())
}

#[test]
fn a_page_whose_nonce_cannot_be_drawn_is_not_written() {
    assert_eq!(refused(App::new(())), ("unwired".to_owned(), 500));
    // An id takes sixteen bytes, and leaves the nonce fifteen.
    let short = App::new(()).random(FakeRandom::of(vec![1; 31]));
    assert_eq!(refused(short), ("nonce".to_owned(), 500));
}

#[test]
fn an_application_with_no_source_for_a_page_s_nonce_does_not_start() {
    assert_eq!(
        unwired(paged(App::new(()))),
        ["GET / takes the nonce of its answer, which `App::random` gives"]
    );
    // It is given one after the route is added, as a host gives it.
    let drawing = paged(App::new(())).random(FakeRandom::seeded(1));
    assert_eq!(unwired(drawing), Vec::<String>::new());
}

#[test]
fn what_starts_an_application_it_does_not_serve_is_asked_for_no_source() {
    let started = paged(App::new(())).start(crate::Runs::everything());
    assert!(lunarlight_testkit::answered(started).unwrap().is_ok());
}

#[test]
fn a_nonce_that_was_not_drawn_says_so() {
    let sentence = "the page needs a nonce, and the source of random bytes could not give one";
    assert_eq!(NonceUndrawn.to_string(), sentence);
    let Refusal::Feature { refused } = Refusal::from(NonceUndrawn) else {
        unreachable!("a feature's refusal");
    };
    assert_eq!(refused.refused(), Some(&NonceUndrawn));
}
