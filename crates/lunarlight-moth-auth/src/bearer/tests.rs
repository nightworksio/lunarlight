use http::header::WWW_AUTHENTICATE;
use http::{HeaderMap, StatusCode};
use lunarlight_moth::{Admission as _, App};
use lunarlight_signin::Sessions;
use lunarlight_token::LEEWAY;

use super::*;
use crate::AppAuth;
use crate::testing::{Ports, bearers, bearing, crypto, get, getting, run};

#[test]
fn a_handler_takes_the_bearer_a_request_was_admitted_with() {
    let ports = Ports::seeded(1);
    let (clock, kv) = (ports.clock.clone(), Arc::clone(&ports.kv));
    let app = App::new(())
        .bearers(bearers("api"), crypto(), clock, Sessions::new(), kv)
        .unwrap()
        .get("/me", |bearer: Bearer| async move {
            bearer.subject().unwrap_or_default().to_owned()
        })
        .unwrap();
    let challenged = |headers: HeaderMap| {
        let refused = get(&app, "/me", headers);
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        refused.headers()[WWW_AUTHENTICATE]
            .to_str()
            .unwrap()
            .to_owned()
    };
    let bearer = ports.authorized("api-1");
    let admitted = get(&app, "/me", bearing(&bearer));
    assert_eq!(admitted.status(), StatusCode::OK);
    assert_eq!(admitted.body(), b"account-7");
    let invalid = "Bearer error=\"invalid_token\"";
    assert_eq!(challenged(HeaderMap::new()), "Bearer");
    assert_eq!(challenged(bearing("Bearer abc")), invalid);
    assert_eq!(challenged(bearing(&ports.authorized("api-2"))), invalid);
    // One that cannot be read is no token to judge.
    let unread = get(&app, "/me", bearing("Bearer"));
    assert_eq!(unread.status(), StatusCode::BAD_REQUEST);
    let request = "Bearer error=\"invalid_request\"";
    assert_eq!(unread.headers()[WWW_AUTHENTICATE], request);
    ports.later(LEEWAY.as_secs().saturating_add(3600));
    assert_eq!(challenged(bearing(&bearer)), invalid);
}

#[test]
fn a_bearer_of_an_application_that_admits_none_is_its_setting_s_fault() {
    let ports = Ports::seeded(1);
    let app = App::new(()).get("/me", |_: Bearer| async {}).unwrap();
    let unadmitted = get(&app, "/me", bearing(&ports.authorized("api-1")));
    assert_eq!(unadmitted.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!unadmitted.headers().contains_key(WWW_AUTHENTICATE));
    assert_eq!(
        Bearer::admitted(&Extensions::new()),
        Err(AuthRefusal(SignInRefusal::Setting {
            what: "admission of bearer tokens"
        }))
    );
}

#[test]
fn a_bearer_is_read_from_the_extensions_of_a_request_admitted_past_the_router() {
    let ports = Ports::seeded(1);
    let admission = BearerAdmission::unheld(bearers("api"), crypto(), ports.clock.clone());
    let admitted = |headers: HeaderMap| {
        let (mut head, _) = getting("/socket", headers).into_parts();
        run(admission.admit(&mut head));
        Bearer::admitted(&head.extensions)
    };
    let bearer = admitted(bearing(&ports.authorized("api-1"))).unwrap();
    assert_eq!(bearer.subject(), Some("account-7"));
    assert_eq!(Bearer::from((*bearer).clone()), bearer);
    assert_eq!(
        admitted(HeaderMap::new()),
        Err(AuthRefusal(SignInRefusal::NoBearer { needs: &[] }))
    );
}
