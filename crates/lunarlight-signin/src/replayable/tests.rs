use http::Uri;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Method, UnansweredKind};
use lunarlight_openid::TokenError;
use lunarlight_rand::Undrawn;
use lunarlight_secret::Secret;
use lunarlight_store::Kv;
use lunarlight_testkit::{FakeRandom, ScriptedHttp};

use super::*;
use crate::flow::FLOW_LASTS;
use crate::provider::tests::{
    TOKEN, answer, crypto, granting, id_token, kept, parameter, provider, published, publishing,
};
use crate::testing::{Ports, carrying, headers, run, shared, written};

mod device;

fn keys(byte: u8) -> CookieKeys {
    CookieKeys::new(shared(byte)).unwrap()
}

fn replayable() -> ReplayableProvider {
    ReplayableProvider::new(provider(), keys(1))
}

fn sealer() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(4))
}

fn begun(ports: &Ports, provider: &ReplayableProvider) -> Redirect {
    run(provider.begin(&sealer(), &ports.random, &ports.clock)).unwrap()
}

/// The browser whose headers are `browser` back at the redirect URI, with the
/// code `code-1` and the state the browser of `begun` was sent with.
fn back(begun: &Redirect, browser: &HeaderMap) -> Callback {
    let state = parameter(begun.url(), "state").unwrap();
    let target: Uri = format!("/signed-in?code=code-1&state={state}")
        .parse()
        .unwrap();
    Callback::new(&target, browser)
}

/// The browser of `begun` back with its own cookie.
fn returned(begun: &Redirect) -> Callback {
    back(begun, &carrying(begun.cookie()))
}

fn finished(
    ports: &Ports,
    provider: &ReplayableProvider,
    http: &ScriptedHttp,
    callback: &Callback,
) -> Result<SignedIn, SignInRefusal> {
    let (verifier, keys) = (crypto(), published());
    run(provider.finish(&sealer(), http, &verifier, &ports.clock, callback, &keys))
}

/// What `callback` is refused as with the provider asked nothing.
fn refused(ports: &Ports, provider: &ReplayableProvider, callback: &Callback) -> SignInRefusal {
    let unasked = ScriptedHttp::default();
    let refused = finished(ports, provider, &unasked, callback).unwrap_err();
    assert_eq!(unasked.sent().len(), 0);
    refused
}

#[test]
fn a_sign_in_is_held_by_the_browser_which_reads_none_of_it() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &replayable());
    let cookie = begun.cookie();
    let value = cookie.value().expose();
    assert_eq!(
        written(cookie),
        format!("__Host-sign-in={value}; Max-Age=600; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    assert_eq!(FLOW_LASTS.as_secs(), 600);
    let state = parameter(begun.url(), "state").unwrap();
    let bytes = lunarlight_encoding::decode_base64url(value).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains(&state));
    assert!(!begun.url().expose().contains(value.as_str()));
    assert_eq!(run(ports.kv.list(&[])).unwrap(), []);
    // The verifier is in the cookie alone, and its challenge in the address.
    assert_eq!(parameter(begun.url(), "code_challenge").unwrap().len(), 43);
    assert_eq!(parameter(begun.url(), "code_verifier"), None);
}

#[test]
fn a_sign_in_is_finished_with_its_verifier_and_its_nonce() {
    let (ports, provider) = (Ports::seeded(1), replayable());
    let begun = begun(&ports, &provider);
    let nonce = parameter(begun.url(), "nonce");
    let http = granting(&id_token(nonce.as_deref()));
    let signed_in = finished(&ports, &provider, &http, &returned(&begun)).unwrap();
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert_eq!(
        written(signed_in.cleared()),
        "__Host-sign-in=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    let body = String::from_utf8(http.sent()[0].body.clone()).unwrap();
    let (_, verifier) = body.split_once("code_verifier=").unwrap();
    let verifier = verifier.split('&').next().unwrap().to_owned();
    let challenge = oauth::Verifier::new(Secret::new(verifier)).unwrap();
    let challenge = challenge.challenge();
    assert_eq!(parameter(begun.url(), "code_challenge"), Some(challenge));
    http.finish().unwrap();
}

#[test]
fn a_sign_in_is_finished_with_the_keys_the_provider_publishes() {
    let (ports, provider) = (Ports::seeded(1), replayable());
    let begun = begun(&ports, &provider);
    let nonce = parameter(begun.url(), "nonce");
    let http = publishing(granting(&id_token(nonce.as_deref())));
    let (sealer, crypto, keys) = (sealer(), crypto(), kept());
    let callback = returned(&begun);
    let finished = provider.finish_kept(&sealer, &http, &crypto, &ports.clock, &callback, &keys);
    let signed_in = run(finished).unwrap();
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert!(written(signed_in.cleared()).starts_with("__Host-sign-in=; Max-Age=0;"));
    http.finish().unwrap();
}

#[test]
fn a_sign_in_begun_in_one_browser_is_finished_in_no_other() {
    let (ports, provider) = (Ports::seeded(1), replayable());
    let (theirs, mine) = (begun(&ports, &provider), begun(&ports, &provider));
    // Somebody has another person's browser follow the answer to their own
    // sign-in: it carries no cookie of a sign-in, or that of its own.
    let without = back(&theirs, &HeaderMap::new());
    assert_eq!(refused(&ports, &provider, &without), SignInRefusal::NoFlow);
    let another = back(&theirs, &carrying(mine.cookie()));
    assert_eq!(refused(&ports, &provider, &another), SignInRefusal::State);
    // And two cookies are nobody's.
    let pair = |redirect: &Redirect| {
        let value = redirect.cookie().value().expose().clone();
        format!("__Host-sign-in={value}")
    };
    let both = headers(&[("cookie", &pair(&mine)), ("cookie", &pair(&theirs))]);
    let both = back(&theirs, &both);
    assert_eq!(refused(&ports, &provider, &both), SignInRefusal::NoFlow);
}

#[test]
fn an_id_token_of_another_sign_in_is_refused() {
    let (ports, provider) = (Ports::seeded(1), replayable());
    let begun = begun(&ports, &provider);
    let http = granting(&id_token(Some("another-sign-ins-nonce")));
    let refused = finished(&ports, &provider, &http, &returned(&begun));
    let wrong = TokenError::WrongNonce;
    assert_eq!(
        refused.unwrap_err(),
        SignInRefusal::IdToken { refused: wrong }
    );
}

#[test]
fn a_sign_in_lasts_as_long_as_the_provider_says_and_no_longer() {
    let ports = Ports::seeded(1);
    let quick = provider().lasts(Duration::from_mins(1));
    let quick = ReplayableProvider::new(quick, keys(1));
    let begun = begun(&ports, &quick);
    assert_eq!(begun.cookie().max_age_seconds(), Some(60));
    ports.later(59);
    let nonce = parameter(begun.url(), "nonce");
    let http = granting(&id_token(nonce.as_deref()));
    assert!(finished(&ports, &quick, &http, &returned(&begun)).is_ok());
    ports.later(1);
    assert_eq!(
        refused(&ports, &quick, &returned(&begun)),
        SignInRefusal::FlowExpired
    );
}

#[test]
fn an_answer_sent_again_asks_the_provider_again_which_refuses_its_code() {
    let (ports, provider) = (Ports::seeded(1), replayable());
    let begun = begun(&ports, &provider);
    let nonce = parameter(begun.url(), "nonce");
    let http = granting(&id_token(nonce.as_deref())).answering(
        Method::Post,
        TOKEN,
        answer(400, r#"{"error":"invalid_grant"}"#),
    );
    assert!(finished(&ports, &provider, &http, &returned(&begun)).is_ok());
    let again = finished(&ports, &provider, &http, &returned(&begun));
    let (reason, code) = (oauth::Reason::Refused, Some("invalid_grant".to_owned()));
    assert_eq!(again.unwrap_err(), SignInRefusal::Exchange { reason, code });
    http.finish().unwrap();
}

#[test]
fn a_sign_in_begun_at_one_provider_is_none_at_another() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &replayable());
    let callback = returned(&begun);
    let client = |id: &str| oauth::Client::basic(id, Secret::new("client-secret".to_owned()));
    let places = [
        (
            "notes",
            "https://id.example/authorize",
            TOKEN,
            "https://notes.example/signed-in",
        ),
        (
            "other",
            "https://id.example/authorize",
            TOKEN,
            "https://notes.example/signed-in",
        ),
        (
            "notes",
            "https://id.test/authorize",
            TOKEN,
            "https://notes.example/signed-in",
        ),
        (
            "notes",
            "https://id.example/authorize",
            "https://id.test/token",
            "https://notes.example/signed-in",
        ),
        (
            "notes",
            "https://id.example/authorize",
            TOKEN,
            "https://notes.example/other",
        ),
    ];
    for (at, (id, authorize, token, redirect)) in places.into_iter().enumerate() {
        let provider = Provider::new(client(id), authorize, token, redirect);
        let provider = ReplayableProvider::new(provider, keys(1));
        if at == 0 {
            let http = granting(&id_token(None));
            assert!(finished(&ports, &provider, &http, &callback).is_ok());
        } else {
            let refused = refused(&ports, &provider, &callback);
            assert_eq!(refused, SignInRefusal::NoFlow, "{id} {token}");
        }
    }
    // Nor is it one under another name, where an application tells two apart
    // by that alone.
    let named = provider().cookie("__Host-other").unwrap();
    let named = ReplayableProvider::new(named, keys(1));
    let moved = format!("__Host-other={}", begun.cookie().value().expose());
    let moved = back(&begun, &headers(&[("cookie", &moved)]));
    assert_eq!(refused(&ports, &named, &moved), SignInRefusal::NoFlow);
}

#[test]
fn a_replaced_key_ends_the_sign_ins_under_way_unless_it_is_named() {
    let ports = Ports::seeded(1);
    let callback = returned(&begun(&ports, &replayable()));
    let after = ReplayableProvider::new(provider(), keys(2));
    assert_eq!(refused(&ports, &after, &callback), SignInRefusal::NoFlow);
    let both = keys(2).sealed_before(shared(1)).unwrap();
    let meanwhile = ReplayableProvider::new(provider(), both);
    let http = ScriptedHttp::default().failing(Method::Post, TOKEN, UnansweredKind::Refused);
    // Its flow is read, and its code sent.
    assert_eq!(
        finished(&ports, &meanwhile, &http, &callback).unwrap_err(),
        SignInRefusal::Unreachable
    );
}

#[test]
fn a_sign_in_is_begun_with_random_bytes_alone() {
    let ports = Ports::seeded(1);
    let drawn = replayable();
    let undrawn = run(drawn.begin(&sealer(), &Undrawn, &ports.clock));
    assert_eq!(undrawn.unwrap_err(), SignInRefusal::Unrandom);
    let unsealed = RustCrypto::new(Undrawn);
    let unsealed = run(drawn.begin(&unsealed, &ports.random, &ports.clock));
    assert_eq!(unsealed.unwrap_err(), SignInRefusal::Unrandom);
}

#[test]
fn it_shows_its_provider_and_none_of_its_keys() {
    let shown = format!("{:?}", replayable());
    let provider = format!("{:?}", replayable().provider());
    assert_eq!(
        shown,
        format!(
            "ReplayableProvider {{ provider: {provider}, keys: CookieKeys {{ older: 0, .. }} }}"
        )
    );
}
