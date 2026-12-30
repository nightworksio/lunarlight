//! A device's sign-in its page's cookie holds.

use super::*;
use crate::device::tests::{codes, pending};
use crate::provider::tests::{DEVICE, granted};

fn device() -> ReplayableProvider {
    ReplayableProvider::new(provider().device(DEVICE), keys(1))
}

fn begun(ports: &Ports, provider: &ReplayableProvider) -> DeviceBegun {
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, codes());
    let begun = run(provider.begin_device(&sealer(), &http, &ports.clock)).unwrap();
    http.finish().unwrap();
    begun
}

fn polled(
    ports: &Ports,
    http: &ScriptedHttp,
    cookie: &SetCookie,
) -> Result<ReplayablePolled, SignInRefusal> {
    let (sealer, verifier, keys) = (sealer(), crypto(), published());
    let (provider, page) = (device(), carrying(cookie));
    run(provider.poll_device(&sealer, http, &verifier, &ports.clock, &page, &keys))
}

/// How long the page waits, and the cookie it was handed.
fn waits(polled: Result<ReplayablePolled, SignInRefusal>) -> (u64, Option<SetCookie>) {
    match polled {
        Ok(ReplayablePolled::Pending { interval, cookie }) => (interval.as_secs(), cookie),
        other => panic!("not pending: {other:?}"),
    }
}

fn answering(body: &str) -> ScriptedHttp {
    ScriptedHttp::default().answering(Method::Post, TOKEN, answer(400, body))
}

#[test]
fn a_device_s_code_is_held_by_its_page_which_reads_none_of_it() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    assert_eq!(begun.user_code().expose(), "WDJB-MJHT");
    assert_eq!(begun.verification_uri(), "https://id.example/activate");
    assert!(begun.verification_uri_complete().is_some());
    assert_eq!(begun.interval(), Duration::from_secs(5));
    let cookie = begun.cookie();
    let value = cookie.value().expose();
    assert_eq!(
        written(cookie),
        format!("__Host-device={value}; Max-Age=900; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    let bytes = lunarlight_encoding::decode_base64url(value).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("device-1"));
    assert!(!format!("{begun:?}").contains("device-1"));
}

#[test]
fn a_page_that_sets_each_cookie_asks_no_more_often_than_the_provider_allows() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    let unasked = ScriptedHttp::default();
    // Too soon: the provider is not asked, and the cookie stays.
    let (left, cookie) = waits(polled(&ports, &unasked, begun.cookie()));
    assert_eq!((left, cookie.is_none()), (5, true));
    ports.later(4);
    assert_eq!(waits(polled(&ports, &unasked, begun.cookie())).0, 1);
    ports.later(1);
    // The provider asks for more time, which the cookie holds from then on.
    let slower = answering(r#"{"error":"slow_down"}"#);
    let answered = polled(&ports, &slower, begun.cookie());
    let shown = format!("{answered:?}");
    assert!(shown.starts_with("Ok(Pending { interval: 10s, cookie: Some(SetCookie { name: \"__Host-device\", value: [REDACTED]"), "{shown}");
    let (wait, cookie) = waits(answered);
    let cookie = cookie.unwrap();
    assert_eq!(wait, 10);
    // It ends when the first one does.
    assert_eq!(cookie.max_age_seconds(), Some(895));
    ports.later(9);
    assert_eq!(waits(polled(&ports, &unasked, &cookie)).0, 1);
    ports.later(1);
    let later = ScriptedHttp::default().answering(Method::Post, TOKEN, pending());
    let (wait, cookie) = waits(polled(&ports, &later, &cookie));
    assert_eq!(wait, 10);
    unasked.finish().unwrap();
    // And however often it is written, it is over when the codes are.
    ports.later(885);
    assert_eq!(
        polled(&ports, &unasked, &cookie.unwrap()).unwrap_err(),
        SignInRefusal::FlowExpired
    );
}

#[test]
fn a_page_that_sends_an_older_cookie_again_asks_the_provider_again() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    ports.later(5);
    let http = ScriptedHttp::default()
        .answering(Method::Post, TOKEN, pending())
        .answering(Method::Post, TOKEN, pending());
    for _ in 0..2 {
        assert_eq!(waits(polled(&ports, &http, begun.cookie())).0, 5);
    }
    // Which is what the type is named for.
    assert_eq!(http.sent().len(), 2);
}

#[test]
fn a_person_who_answered_is_signed_in() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    ports.later(5);
    let token = id_token(None);
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, granted(Some(&token)));
    let Ok(ReplayablePolled::SignedIn(signed_in)) = polled(&ports, &http, begun.cookie()) else {
        panic!("signed in");
    };
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert!(written(signed_in.cleared()).starts_with("__Host-device=; Max-Age=0;"));
    let shown = format!("{:?}", ReplayablePolled::SignedIn(signed_in));
    assert!(shown.starts_with("SignedIn(SignedIn { token: "), "{shown}");
    assert!(!shown.contains("access-1"), "{shown}");
    let body = String::from_utf8(http.sent()[0].body.clone()).unwrap();
    assert!(body.contains("device_code=device-1"));
}

#[test]
fn a_person_who_answered_is_signed_in_with_the_keys_the_provider_publishes() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    let page = carrying(begun.cookie());
    let (sealer, crypto, keys, device) = (sealer(), crypto(), kept(), device());
    let poll = |http: &ScriptedHttp| {
        run(device.poll_device_kept(&sealer, http, &crypto, &ports.clock, &page, &keys))
    };
    assert_eq!(waits(poll(&ScriptedHttp::default())).0, 5);
    ports.later(5);
    let token = id_token(None);
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, granted(Some(&token)));
    let http = publishing(http);
    let Ok(ReplayablePolled::SignedIn(signed_in)) = poll(&http) else {
        panic!("signed in");
    };
    assert_eq!(signed_in.subject(), Some("person-1"));
    http.finish().unwrap();
}

#[test]
fn a_person_who_refused_is_not_signed_in() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &device());
    ports.later(5);
    let refused = polled(
        &ports,
        &answering(r#"{"error":"access_denied"}"#),
        begun.cookie(),
    );
    let code = Some("access_denied".to_owned());
    assert_eq!(refused.unwrap_err(), SignInRefusal::Denied { code });
}

#[test]
fn a_browser_s_sign_in_is_no_device_s_and_a_device_s_is_no_browser_s() {
    let ports = Ports::seeded(1);
    let named = |provider: Provider| ReplayableProvider::new(provider, keys(1));
    // One name for both, so that the purpose alone tells them apart.
    let one = provider().device(DEVICE).cookie("__Host-one").unwrap();
    let one = named(one.device_cookie("__Host-one").unwrap());
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, codes());
    let device = run(one.begin_device(&sealer(), &http, &ports.clock)).unwrap();
    let browser = super::begun(&ports, &one);
    let unasked = ScriptedHttp::default();
    let swapped = back(&browser, &carrying(device.cookie()));
    assert_eq!(refused(&ports, &one, &swapped), SignInRefusal::NoFlow);
    let page = carrying(browser.cookie());
    let (sealer, verifier, keys) = (sealer(), crypto(), published());
    let polled = one.poll_device(&sealer, &unasked, &verifier, &ports.clock, &page, &keys);
    assert_eq!(run(polled).unwrap_err(), SignInRefusal::NoFlow);
}

#[test]
fn a_device_code_longer_than_a_cookie_is_refused_and_not_lost() {
    let ports = Ports::seeded(1);
    let codes = format!(
        r#"{{"device_code":"{}","user_code":"A","verification_uri":"https://id.example/a","expires_in":900}}"#,
        "x".repeat(3_000)
    );
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, answer(200, &codes));
    let begun = run(device().begin_device(&sealer(), &http, &ports.clock));
    assert_eq!(begun.unwrap_err(), SignInRefusal::Overfull { what: FLOW });
    http.finish().unwrap();
}
