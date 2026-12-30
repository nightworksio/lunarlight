use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_http::{Method, UnansweredKind};
use lunarlight_store::{Current, Kv, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, FakeRandom, ScriptedHttp};

use super::*;
use crate::provider::tests::{
    DEVICE, TOKEN, answer, crypto, granted, id_token, kept, provider, published, publishing,
};
use crate::testing::{Ports, carrying, run, written};

/// The device authorization endpoint's codes, which last fifteen
/// minutes and are asked after every five seconds.
pub(crate) fn codes() -> lunarlight_http::Response {
    let codes = New::Object(vec![
        ("device_code", New::String("device-1")),
        ("user_code", New::String("WDJB-MJHT")),
        (
            "verification_uri",
            New::String("https://id.example/activate"),
        ),
        (
            "verification_uri_complete",
            New::String("https://id.example/activate?user_code=WDJB-MJHT"),
        ),
        ("expires_in", New::Number("900")),
        ("interval", New::Number("5")),
    ]);
    answer(200, &codes.compact())
}

/// The token endpoint's answer that the person has not answered yet.
pub(crate) fn pending() -> lunarlight_http::Response {
    answer(400, r#"{"error":"authorization_pending"}"#)
}

fn device() -> Provider {
    provider().device(DEVICE)
}

fn begun(ports: &Ports, provider: &Provider) -> DeviceBegun {
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, codes());
    let begun =
        run(provider.begin_device(&ports.kv, &http, &ports.random, &ports.clock, None)).unwrap();
    http.finish().unwrap();
    begun
}

fn polled<H: Http>(
    ports: &Ports,
    provider: &Provider,
    http: &H,
    begun: &DeviceBegun,
) -> Result<Polled, SignInRefusal> {
    let page = carrying(begun.cookie());
    let (verifier, keys) = (crypto(), published());
    run(provider.poll_device(&ports.kv, http, &verifier, &ports.clock, &page, &keys))
}

fn waits(polled: Result<Polled, SignInRefusal>) -> u64 {
    match polled {
        Ok(Polled::Pending { interval }) => interval.as_secs(),
        other => panic!("not pending: {other:?}"),
    }
}

#[test]
fn a_device_is_shown_its_user_code_and_never_its_device_code() {
    let ports = Ports::seeded(1);
    let provider = device();
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, codes());
    let begun =
        run(provider.begin_device(&ports.kv, &http, &ports.random, &ports.clock, None)).unwrap();
    let body = String::from_utf8(http.sent()[0].body.clone()).unwrap();
    assert!(body.contains("scope=openid+email"));
    http.finish().unwrap();
    assert_eq!(begun.user_code().expose(), "WDJB-MJHT");
    assert_eq!(begun.verification_uri(), "https://id.example/activate");
    assert_eq!(
        begun.verification_uri_complete().unwrap().expose(),
        "https://id.example/activate?user_code=WDJB-MJHT"
    );
    assert_eq!(begun.interval(), Duration::from_secs(5));
    let cookie = begun.cookie();
    assert_eq!(cookie.name(), DEVICE_COOKIE);
    assert_eq!(
        cookie.max_age_seconds(),
        Some(900),
        "as long as the codes last"
    );
    let kept = run(ports.kv.list(&["auth".to_owned(), "device".to_owned()])).unwrap();
    assert_eq!(kept.len(), 1);
    let shown = format!("{begun:?}");
    assert!(
        shown.starts_with("DeviceBegun { verification_uri: "),
        "{shown}"
    );
    assert!(shown.contains("cookie: SetCookie {"), "{shown}");
    assert!(!shown.contains("WDJB-MJHT"));
    assert!(!shown.contains("device-1"));
    assert!(!shown.contains(cookie.value().expose().as_str()));
}

#[test]
fn a_device_is_signed_in_once_answered_and_asks_no_more_often_than_allowed() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let id_token = id_token(None);
    let http = ScriptedHttp::default()
        .answering(Method::Post, TOKEN, pending())
        .answering(Method::Post, TOKEN, answer(400, r#"{"error":"slow_down"}"#))
        .answering(Method::Post, TOKEN, granted(Some(id_token.as_str())));
    // Asked at once, the provider is not asked: its interval has not
    // passed.
    assert_eq!(waits(polled(&ports, &provider, &http, &begun)), 5);
    ports.later(2);
    assert_eq!(waits(polled(&ports, &provider, &http, &begun)), 3);
    ports.later(3);
    assert_eq!(
        waits(polled(&ports, &provider, &http, &begun)),
        5,
        "pending"
    );
    assert_eq!(http.sent().len(), 1);
    ports.later(4);
    assert_eq!(waits(polled(&ports, &provider, &http, &begun)), 1);
    ports.later(1);
    assert_eq!(
        waits(polled(&ports, &provider, &http, &begun)),
        10,
        "slower by five"
    );
    ports.later(9);
    assert_eq!(waits(polled(&ports, &provider, &http, &begun)), 1);
    assert_eq!(http.sent().len(), 2);
    ports.later(1);
    let Ok(Polled::SignedIn(signed_in)) = polled(&ports, &provider, &http, &begun) else {
        panic!("signed in");
    };
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert_eq!(
        written(signed_in.cleared()),
        "__Host-device=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    // The device code was sent each time, and is exchanged once.
    let body = String::from_utf8(http.sent()[2].body.clone()).unwrap();
    assert!(body.contains("device_code=device-1"));
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::NoFlow
    );
    http.finish().unwrap();
}

/// A token endpoint that, as it is asked, lets `meanwhile` run first:
/// another page that polls the same sign-in while this one waits for the
/// provider.
struct Overlapped<'h, M> {
    meanwhile: M,
    http: &'h ScriptedHttp,
}

impl<M: Fn() + Sync> Http for Overlapped<'_, M> {
    async fn send(
        &self,
        request: lunarlight_http::Request,
    ) -> Result<lunarlight_http::Response, lunarlight_http::HttpError> {
        (self.meanwhile)();
        self.http.send(request).await
    }
}

#[test]
fn two_pages_that_ask_at_once_ask_the_provider_once_and_keep_the_sign_in() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let id_token = id_token(None);
    let granting =
        ScriptedHttp::default().answering(Method::Post, TOKEN, granted(Some(id_token.as_str())));
    let unasked = ScriptedHttp::default();
    let waited = std::sync::Mutex::new(None);
    let overlapped = Overlapped {
        meanwhile: || {
            let other = waits(polled(&ports, &provider, &unasked, &begun));
            *waited.lock().unwrap() = Some(other);
        },
        http: &granting,
    };
    ports.later(5);
    let Ok(Polled::SignedIn(signed_in)) = polled(&ports, &provider, &overlapped, &begun) else {
        panic!("signed in");
    };
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert_eq!(
        *waited.lock().unwrap(),
        Some(5),
        "the other page waits the interval out"
    );
    unasked.finish().unwrap();
    granting.finish().unwrap();
}

/// The store of a page whose sign-in another page writes just before
/// this one claims its turn, as two pages that poll at once do.
struct Overtaken<'k> {
    kv: &'k FakeKv,
    overtaken: AtomicBool,
}

impl Current for Overtaken<'_> {}

impl Kv for Overtaken<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.kv.get(key)
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        let first = !self.overtaken.swap(true, Ordering::SeqCst);
        async move {
            if first {
                let held = self.kv.get(key).await?.unwrap();
                let again = self.kv.set_if(key, held.value, Some(held.versionstamp));
                again.await?.unwrap();
            }
            self.kv.set_if(key, value, expected).await
        }
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.kv.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.kv.list(prefix)
    }
}

#[test]
fn a_page_whose_turn_another_page_took_waits_and_asks_nothing() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let overtaken = Overtaken {
        kv: &ports.kv,
        overtaken: AtomicBool::new(false),
    };
    ports.later(5);
    let unasked = ScriptedHttp::default();
    let page = carrying(begun.cookie());
    let (verifier, keys) = (crypto(), published());
    let polled = provider.poll_device(&overtaken, &unasked, &verifier, &ports.clock, &page, &keys);
    assert_eq!(waits(run(polled)), 5);
    unasked.finish().unwrap();
}

#[test]
fn a_provider_that_is_busy_is_asked_less_often() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let mut busy = answer(503, "");
    busy.headers.add("Retry-After", "30".into());
    let http = ScriptedHttp::default()
        .answering(Method::Post, TOKEN, answer(429, ""))
        .answering(Method::Post, TOKEN, busy);
    ports.later(5);
    assert_eq!(
        waits(polled(&ports, &provider, &http, &begun)),
        10,
        "twice the interval"
    );
    ports.later(10);
    assert_eq!(
        waits(polled(&ports, &provider, &http, &begun)),
        30,
        "as long as it asked"
    );
    http.finish().unwrap();
}

#[test]
fn a_person_who_refuses_or_codes_that_run_out_end_the_sign_in() {
    let ports = Ports::seeded(1);
    let provider = device();
    for code in ["access_denied", "expired_token"] {
        let begun = begun(&ports, &provider);
        let refused = answer(400, &format!(r#"{{"error":"{code}"}}"#));
        let http = ScriptedHttp::default().answering(Method::Post, TOKEN, refused);
        ports.later(5);
        assert_eq!(
            polled(&ports, &provider, &http, &begun).unwrap_err(),
            SignInRefusal::Denied {
                code: Some(code.to_owned())
            }
        );
        assert_eq!(
            polled(&ports, &provider, &http, &begun).unwrap_err(),
            SignInRefusal::NoFlow
        );
        http.finish().unwrap();
    }
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, answer(200, "[]"));
    ports.later(5);
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::Exchange {
            reason: oauth::Reason::Malformed,
            code: None,
        }
    );
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::NoFlow
    );
    http.finish().unwrap();
}

#[test]
fn a_token_endpoint_that_does_not_answer_is_asked_again() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default().failing(Method::Post, TOKEN, UnansweredKind::TimedOut);
    ports.later(5);
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::Unreachable
    );
    http.finish().unwrap();
    // The turn it took stands, so the provider is asked again once its
    // interval has passed.
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, pending());
    assert_eq!(
        waits(polled(&ports, &provider, &http, &begun)),
        5,
        "the flow stands"
    );
    assert_eq!(http.sent(), Vec::<lunarlight_http::Request>::new());
    ports.later(5);
    assert_eq!(waits(polled(&ports, &provider, &http, &begun)), 5);
    http.finish().unwrap();
}

#[test]
fn a_device_whose_codes_ran_out_or_another_page_finds_no_sign_in() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default();
    let (verifier, keys) = (crypto(), published());
    let other = HeaderMap::new();
    let elsewhere =
        run(provider.poll_device(&ports.kv, &http, &verifier, &ports.clock, &other, &keys));
    assert_eq!(elsewhere.unwrap_err(), SignInRefusal::NoFlow);
    ports.later(900);
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::FlowExpired
    );
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::NoFlow
    );
    http.finish().unwrap();
}

#[test]
fn an_id_token_a_device_is_granted_is_checked() {
    let ports = Ports::seeded(1);
    let provider = device();
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, granted(None));
    ports.later(5);
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::NoIdToken
    );
    assert_eq!(
        polled(&ports, &provider, &http, &begun).unwrap_err(),
        SignInRefusal::NoFlow
    );
    http.finish().unwrap();
}

#[test]
fn a_device_is_signed_in_with_keys_that_are_fetched_and_kept() {
    let ports = Ports::seeded(1);
    let (provider, keys, verifier) = (device(), kept(), crypto());
    let poll = |http: &ScriptedHttp, begun: &DeviceBegun| {
        let page = carrying(begun.cookie());
        run(provider.poll_device_kept(&ports.kv, http, &verifier, &ports.clock, &page, &keys))
    };
    for asked in [true, false] {
        let begun = begun(&ports, &provider);
        // Nothing is asked before the interval has passed.
        let early = ScriptedHttp::default();
        assert_eq!(waits(poll(&early, &begun)), 5);
        early.finish().unwrap();
        ports.later(5);
        let http =
            ScriptedHttp::default().answering(Method::Post, TOKEN, granted(Some(&id_token(None))));
        let http = if asked { publishing(http) } else { http };
        let Ok(Polled::SignedIn(signed_in)) = poll(&http, &begun) else {
            panic!("the person has answered");
        };
        assert_eq!(signed_in.subject(), Some("person-1"));
        assert_eq!(signed_in.cleared().name(), crate::device::DEVICE_COOKIE);
        http.finish().unwrap();
    }
    // The keys of a provider that does not answer are refused as they are
    // for a browser's sign-in, and the device's sign-in is over.
    let begun = begun(&ports, &provider);
    ports.later(5);
    let http = ScriptedHttp::default()
        .answering(Method::Post, TOKEN, granted(Some(&id_token(None))))
        .failing(
            Method::Get,
            "https://id.example/keys",
            UnansweredKind::TimedOut,
        );
    let page = carrying(begun.cookie());
    let refused =
        run(provider.poll_device_kept(&ports.kv, &http, &verifier, &ports.clock, &page, &kept()));
    assert_eq!(refused.unwrap_err(), SignInRefusal::Unreachable);
    http.finish().unwrap();
}

#[test]
fn no_device_is_begun_without_an_endpoint_codes_or_random_bytes() {
    let ports = Ports::seeded(1);
    let none = ScriptedHttp::default();
    let begin = |provider: &Provider, http: &ScriptedHttp, random: &FakeRandom| {
        run(provider.begin_device(&ports.kv, http, random, &ports.clock, None)).unwrap_err()
    };
    let setting = SignInRefusal::Setting {
        what: "provider's device authorization endpoint",
    };
    assert_eq!(begin(&provider(), &none, &ports.random), setting);
    let plain = provider().device("http://id.example/device");
    assert_eq!(begin(&plain, &none, &ports.random), setting);
    none.finish().unwrap();
    let refused = ScriptedHttp::default().answering(
        Method::Post,
        DEVICE,
        answer(400, r#"{"error":"invalid_client"}"#),
    );
    assert_eq!(
        begin(&device(), &refused, &ports.random),
        SignInRefusal::Exchange {
            reason: oauth::Reason::Refused,
            code: Some("invalid_client".to_owned()),
        }
    );
    refused.finish().unwrap();
    let silent = ScriptedHttp::default().failing(Method::Post, DEVICE, UnansweredKind::TimedOut);
    assert_eq!(
        begin(&device(), &silent, &ports.random),
        SignInRefusal::Unreachable
    );
    silent.finish().unwrap();
    let http = ScriptedHttp::default().answering(Method::Post, DEVICE, codes());
    assert_eq!(
        begin(&device(), &http, &FakeRandom::of(Vec::new())),
        SignInRefusal::Unrandom
    );
    http.finish().unwrap();
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_device_sign_in_is_named_as_the_application_says() {
    let ports = Ports::seeded(1);
    let provider = device().device_cookie("__Host-tv").unwrap().prefix("tv");
    let begun = begun(&ports, &provider);
    assert_eq!(begun.cookie().name(), "__Host-tv");
    assert_eq!(run(ports.kv.list(&["tv".to_owned()])).unwrap().len(), 1);
    assert_eq!(
        device().device_cookie("no good").unwrap_err(),
        SignInRefusal::Setting {
            what: "flow's cookie"
        }
    );
}
