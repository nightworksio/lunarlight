use http::header::SET_COOKIE;

use super::*;
use crate::testing::{headers, written};

#[test]
fn a_cookie_is_read_from_every_cookie_header_and_two_of_one_name_are_many() {
    let none = headers(&[("cookie", "theme=dark")]);
    assert!(matches!(
        presented(&none, "__Host-session"),
        Presented::Absent
    ));
    let one = headers(&[("cookie", "theme=dark"), ("cookie", "__Host-session=abc")]);
    match presented(&one, "__Host-session") {
        Presented::One(value) => assert_eq!(value.expose(), "abc"),
        Presented::Absent | Presented::Many => panic!("the cookie is there once"),
    }
    let twice = headers(&[("cookie", "__Host-session=abc; __Host-session=def")]);
    assert!(matches!(
        presented(&twice, "__Host-session"),
        Presented::Many
    ));
    let apart = headers(&[
        ("cookie", "__Host-session=abc"),
        ("cookie", "__Host-session=def"),
    ]);
    assert!(matches!(
        presented(&apart, "__Host-session"),
        Presented::Many
    ));
    // A name is matched as it is written: a cookie's name has case.
    let other_case = headers(&[("cookie", "__host-session=abc")]);
    assert!(matches!(
        presented(&other_case, "__Host-session"),
        Presented::Absent
    ));
}

#[test]
fn a_cookie_header_that_is_not_text_is_read_past() {
    let mut map = HeaderMap::new();
    map.append(
        COOKIE,
        HeaderValue::from_bytes(b"__Host-session=\xff").unwrap(),
    );
    map.append(COOKIE, HeaderValue::from_static("__Host-session=abc"));
    match presented(&map, "__Host-session") {
        Presented::One(value) => assert_eq!(value.expose(), "abc"),
        Presented::Absent | Presented::Many => panic!("the readable cookie is there once"),
    }
}

#[test]
fn a_cookie_is_secure_http_only_lax_and_for_the_whole_host_by_default() {
    let jar = Jar::fixed("__Host-session");
    let cookie = jar
        .issued(
            Secret::new("abc".to_owned()),
            Duration::from_secs(90),
            "cookie",
        )
        .unwrap();
    assert_eq!(
        written(&cookie),
        "__Host-session=abc; Max-Age=90; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    assert_eq!(cookie.domain_named(), None);
    let strict = jar
        .strict()
        .issued(
            Secret::new("abc".to_owned()),
            Duration::from_secs(1),
            "cookie",
        )
        .unwrap();
    assert!(written(&strict).ends_with("; SameSite=Strict"));
}

#[test]
fn a_cookie_lasts_no_longer_than_a_browser_keeps_one() {
    let jar = Jar::fixed("__Host-session");
    for lasts in [
        Duration::from_secs(u64::MAX),
        Duration::from_hours(500 * 24),
    ] {
        let cookie = jar
            .issued(Secret::new("abc".to_owned()), lasts, "cookie")
            .unwrap();
        assert_eq!(cookie.max_age_seconds(), Some(MOST_MAX_AGE));
    }
}

#[test]
fn a_cleared_cookie_is_empty_and_lasts_no_time() {
    let cleared = Jar::fixed("__Host-sign-in").cleared("cookie").unwrap();
    assert_eq!(
        written(&cleared),
        "__Host-sign-in=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
}

#[test]
fn a_cookie_is_named_by_a_token_alone() {
    assert_eq!(
        Jar::named("__Host-mine", "cookie").unwrap().name(),
        "__Host-mine"
    );
    for name in ["", "two words", "semi;colon", "é"] {
        assert_eq!(
            Jar::named(name, "the cookie"),
            Err(SignInRefusal::Setting { what: "the cookie" }),
            "{name}"
        );
    }
}

#[test]
fn a_value_no_cookie_holds_is_refused_as_a_setting() {
    let jar = Jar::fixed("__Host-session");
    let refused = jar.issued(
        Secret::new("a;b".to_owned()),
        Duration::from_secs(1),
        "the value",
    );
    assert_eq!(refused, Err(SignInRefusal::Setting { what: "the value" }));
}

#[test]
fn a_cookie_is_set_in_a_header_of_its_own_marked_sensitive() {
    let jar = Jar::fixed("__Host-session");
    let first = jar
        .issued(
            Secret::new("abc".to_owned()),
            Duration::from_secs(1),
            "cookie",
        )
        .unwrap();
    let second = Jar::fixed("__Host-sign-in").cleared("cookie").unwrap();
    let mut response = Response::new(());
    set(&mut response, &first, "cookie").unwrap();
    set(&mut response, &second, "cookie").unwrap();
    let set: Vec<&HeaderValue> = response.headers().get_all(SET_COOKIE).iter().collect();
    assert_eq!(set.len(), 2);
    assert!(set.iter().all(|value| value.is_sensitive()));
    assert_eq!(set[0].to_str().unwrap(), written(&first));
    assert_eq!(set[1].to_str().unwrap(), written(&second));
}

#[test]
fn a_cookie_is_set_beside_those_that_are_there_and_kept_out_of_a_log() {
    let jar = Jar::fixed("__Host-one");
    let mut response = Response::new(());
    set_cookie(&mut response, &jar.cleared("test").unwrap()).unwrap();
    set_cookie(
        &mut response,
        &Jar::fixed("__Host-two").cleared("test").unwrap(),
    )
    .unwrap();
    let set: Vec<&HeaderValue> = response.headers().get_all(SET_COOKIE).iter().collect();
    assert_eq!(set.len(), 2);
    assert!(set[0].to_str().unwrap().starts_with("__Host-one=;"));
    assert!(set.iter().all(|value| value.is_sensitive()));
}
