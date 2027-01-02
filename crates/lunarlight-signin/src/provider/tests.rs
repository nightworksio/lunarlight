use http::header::{LOCATION, SET_COOKIE};
use lunarlight_crypto::{Algorithm, Jwk, PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::encode_base64url;
use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_store::Kv;
use lunarlight_testkit::{FakeRandom, ScriptedHttp};

use super::*;
use crate::testing::{NOW, Ports, carrying, overtaken, run, written};

pub(crate) const ISSUER: &str = "https://id.example";
pub(crate) const TOKEN: &str = "https://id.example/token";
pub(crate) const DEVICE: &str = "https://id.example/device";
const AUTHORIZE: &str = "https://id.example/authorize";
const KEYS: &str = "https://id.example/keys";
const REVOKE: &str = "https://id.example/revoke";
const REDIRECT: &str = "https://notes.example/signed-in";
const CLIENT: &str = "notes";

/// What signs and checks here: `RustCrypto`, with random bytes it never
/// draws for Ed25519.
pub(crate) fn crypto() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(5))
}

/// The provider's key: Ed25519, from a seed of 32 fives, in RFC 8410's
/// PKCS#8, so that no private key is written down.
fn signing_key() -> PrivateKey {
    let mut der = vec![
        0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20,
    ];
    der.extend([5; 32]);
    PrivateKey::from_pkcs8(Secret::new(der)).unwrap()
}

/// The keys the provider publishes: the public half of its one key.
pub(crate) fn published() -> JwkSet {
    let public = crypto().public_half(&signing_key()).unwrap();
    JwkSet::of([Jwk::public_of(public).unwrap().with_id("one")])
}

/// An ID token the provider signs for the person `person-1`, issued now
/// for five minutes, carrying `nonce` where there is one.
pub(crate) fn id_token(nonce: Option<&str>) -> String {
    let mut claims = vec![
        ("iss", New::String(ISSUER)),
        ("sub", New::String("person-1")),
        ("aud", New::String(CLIENT)),
        ("iat", New::from(NOW)),
        ("exp", New::from(NOW + 300)),
    ];
    if let Some(nonce) = nonce {
        claims.push(("nonce", New::String(nonce)));
    }
    let head = New::Object(vec![
        ("alg", New::String("EdDSA")),
        ("kid", New::String("one")),
    ]);
    let input = [head, New::Object(claims)]
        .map(|part| encode_base64url(part.compact().as_bytes()))
        .join(".");
    let key = signing_key();
    let signature = crypto()
        .signed(
            Algorithm::Ed25519,
            SigningKey::Private(&key),
            input.as_bytes(),
        )
        .unwrap();
    format!("{input}.{}", encode_base64url(&signature))
}

/// The token endpoint's answer of `status` and the JSON `body`.
pub(crate) fn answer(status: u16, body: &str) -> lunarlight_http::Response {
    lunarlight_http::Response::new(status, Headers::new(), body)
}

/// The token endpoint's grant of an access token and a refresh token,
/// with `id_token` where there is one.
pub(crate) fn granted(id_token: Option<&str>) -> lunarlight_http::Response {
    let mut members = vec![
        ("access_token", New::String("access-1")),
        ("token_type", New::String("Bearer")),
        ("refresh_token", New::String("refresh-1")),
    ];
    if let Some(id_token) = id_token {
        members.push(("id_token", New::String(id_token)));
    }
    answer(200, &New::Object(members).compact())
}

/// A provider's token endpoint that grants the ID token `id_token`, once.
pub(crate) fn granting(id_token: &str) -> ScriptedHttp {
    ScriptedHttp::default().answering(Method::Post, TOKEN, granted(Some(id_token)))
}

/// The provider's keys as the application keeps them, none fetched yet.
pub(crate) fn kept() -> oauth::ProviderKeys {
    let document = New::Object(vec![
        ("issuer", New::String(ISSUER)),
        ("jwks_uri", New::String(KEYS)),
    ]);
    let metadata = oauth::Metadata::read(&answer(200, &document.compact()), ISSUER).unwrap();
    oauth::ProviderKeys::new(&metadata).unwrap()
}

/// `http`, which also answers with the keys the provider publishes, once.
pub(crate) fn publishing(http: ScriptedHttp) -> ScriptedHttp {
    http.answering(Method::Get, KEYS, answer(200, &published().to_json()))
}

/// The application's provider: `OpenID` Connect, asking for `email`.
pub(crate) fn provider() -> Provider {
    let client = oauth::Client::basic(CLIENT, Secret::new("client-secret".to_owned()));
    Provider::new(client, AUTHORIZE, TOKEN, REDIRECT)
        .scope("email")
        .openid(Rules::new(ISSUER, CLIENT))
}

/// The value of the parameter `name` in `url`'s query.
pub(crate) fn parameter(url: &Secret<String>, name: &str) -> Option<String> {
    let (_, query) = url.expose().split_once('?')?;
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(named, _)| *named == name)
        .map(|(_, value)| value.to_owned())
}

/// A sign-in begun, and what the browser was sent to the provider with.
pub(crate) struct Begun {
    pub(crate) redirect: Redirect,
    pub(crate) state: String,
    pub(crate) nonce: Option<String>,
}

pub(crate) fn begun(ports: &Ports, provider: &Provider) -> Begun {
    let redirect = run(provider.begin(&ports.kv, &ports.random, &ports.clock, None)).unwrap();
    let state = parameter(redirect.url(), "state").unwrap();
    let nonce = parameter(redirect.url(), "nonce");
    Begun {
        redirect,
        state,
        nonce,
    }
}

/// The browser that began `begun` back at the redirect URI with `query`.
fn back(begun: &Begun, query: &str) -> Callback {
    let target: Uri = format!("/signed-in?{query}").parse().unwrap();
    Callback::new(&target, &carrying(begun.redirect.cookie()))
}

/// The same browser back with the code `code-1` and its state.
pub(crate) fn coded(begun: &Begun) -> Callback {
    back(begun, &format!("code=code-1&state={}", begun.state))
}

pub(crate) fn finished(
    ports: &Ports,
    provider: &Provider,
    http: &ScriptedHttp,
    callback: &Callback,
) -> Result<SignedIn, SignInRefusal> {
    let verifier = crypto();
    let keys = published();
    run(provider.finish(&ports.kv, http, &verifier, &ports.clock, callback, &keys))
}

/// The sign-in `callback` came back to, finished with the keys `keys`
/// keeps.
fn finished_kept(
    ports: &Ports,
    provider: &Provider,
    http: &ScriptedHttp,
    callback: &Callback,
    keys: &oauth::ProviderKeys,
) -> Result<SignedIn, SignInRefusal> {
    run(provider.finish_kept(&ports.kv, http, &crypto(), &ports.clock, callback, keys))
}

#[test]
fn a_sign_in_sends_the_browser_with_a_state_a_challenge_and_a_nonce() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &provider());
    let url = begun.redirect.url().expose();
    assert!(url.starts_with("https://id.example/authorize?response_type=code&client_id=notes&"));
    let parameter = |name| parameter(begun.redirect.url(), name);
    assert_eq!(
        parameter("redirect_uri").unwrap(),
        "https%3A%2F%2Fnotes.example%2Fsigned-in"
    );
    assert_eq!(parameter("scope").unwrap(), "openid+email");
    assert_eq!(parameter("code_challenge_method").unwrap(), "S256");
    assert_eq!(parameter("code_challenge").unwrap().len(), 43);
    assert_eq!(begun.state.len(), 43);
    assert_eq!(begun.nonce.as_ref().unwrap().len(), 43);
    assert_ne!(begun.nonce.as_ref(), Some(&begun.state));
    // The sign-in is kept, and the browser holds only the token that
    // names it.
    let cookie = begun.redirect.cookie();
    assert_eq!(cookie.name(), SIGN_IN_COOKIE);
    assert_eq!(cookie.max_age_seconds(), Some(600));
    let kept = run(ports.kv.list(&["auth".to_owned(), "sign-in".to_owned()])).unwrap();
    assert_eq!(kept.len(), 1);
    let record = String::from_utf8(kept[0].value.clone()).unwrap();
    assert!(record.contains(&begun.state));
    assert!(record.contains(begun.nonce.as_ref().unwrap()));
    assert!(!url.contains(cookie.value().expose().as_str()));
    // Nothing of it is shown.
    let shown = format!("{:?}", begun.redirect);
    assert_eq!(
        shown,
        "Redirect { url: [REDACTED], cookie: SetCookie { name: \"__Host-sign-in\", value: [REDACTED], expires: None, max_age: Some(600), domain: None, path: Some(\"/\"), secure: true, http_only: true, same_site: Some(Lax) } }"
    );
    assert!(!shown.contains(&begun.state));
    assert!(!shown.contains(cookie.value().expose().as_str()));
    assert_eq!(format!("{:?}", coded(&begun)), "Callback { .. }");
}

#[test]
fn a_sign_in_is_finished_once_with_its_verifier_and_its_nonce() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let id_token = id_token(begun.nonce.as_deref());
    let http = granting(&id_token);
    let signed_in = finished(&ports, &provider, &http, &coded(&begun)).unwrap();
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert_eq!(signed_in.id_token().unwrap().issuer(), ISSUER);
    assert_eq!(signed_in.token().access_token().expose(), "access-1");
    assert_eq!(
        signed_in.token().refresh_token().unwrap().expose(),
        "refresh-1"
    );
    assert_eq!(
        written(signed_in.cleared()),
        "__Host-sign-in=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    // The code went with the verifier whose challenge the browser carried.
    let sent = http.sent();
    let body = String::from_utf8(sent[0].body.clone()).unwrap();
    assert!(body.contains("grant_type=authorization_code"));
    assert!(body.contains("code=code-1"));
    assert!(body.contains("code_verifier="));
    assert!(body.contains("redirect_uri=https%3A%2F%2Fnotes.example%2Fsigned-in"));
    http.finish().unwrap();
    let shown = format!("{signed_in:?}");
    assert!(shown.starts_with(
        "SignedIn { token: Token { access: [REDACTED:access_token], kind: Some(\"Bearer\"), lasts: None, refresh: Some([REDACTED:refresh_token]), id: Some([REDACTED:id_token]), scope: None, issued: None }, id_token: Some(IdToken { issuer: \"https://id.example\", subject: [REDACTED], claims: [REDACTED], "
    ), "{shown}");
    assert!(shown.ends_with(" }), user_info: None, .. }"), "{shown}");
    assert!(!shown.contains("access-1"));
    assert!(!shown.contains("refresh-1"));
    assert!(!shown.contains("person-1"));
}

#[test]
fn a_sign_in_begun_at_one_provider_is_finished_at_another_made_anew() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &provider());
    let moved = "https://id.example/moved/token";
    let client = oauth::Client::basic(CLIENT, Secret::new("client-secret".to_owned()));
    let anew = Provider::new(client, AUTHORIZE, moved, REDIRECT).openid(Rules::new(ISSUER, CLIENT));
    let token = id_token(begun.nonce.as_deref());
    let http = ScriptedHttp::default().answering(Method::Post, moved, granted(Some(&token)));
    let signed_in = finished(&ports, &anew, &http, &coded(&begun)).unwrap();
    assert_eq!(signed_in.subject(), Some("person-1"));
    http.finish().unwrap();
}

#[test]
fn a_sign_in_is_finished_with_keys_that_are_fetched_once_and_kept() {
    let ports = Ports::seeded(1);
    let (provider, keys) = (provider(), kept());
    for asked in [true, false] {
        let begun = begun(&ports, &provider);
        let id_token = id_token(begun.nonce.as_deref());
        let http = granting(&id_token);
        let http = if asked { publishing(http) } else { http };
        let signed_in = finished_kept(&ports, &provider, &http, &coded(&begun), &keys).unwrap();
        assert_eq!(signed_in.subject(), Some("person-1"));
        assert_eq!(
            written(signed_in.cleared()),
            "__Host-sign-in=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
        );
        http.finish().unwrap();
    }
    // The nonce is held to as ever.
    let begun = begun(&ports, &provider);
    let http = granting(&id_token(Some("another-sign-ins-nonce")));
    assert_eq!(
        finished_kept(&ports, &provider, &http, &coded(&begun), &keys).unwrap_err(),
        SignInRefusal::IdToken {
            refused: TokenError::WrongNonce
        }
    );
    http.finish().unwrap();
}

#[test]
fn whoever_a_provider_signed_in_begins_no_session_that_outlives_a_reset() {
    let ports = Ports::seeded(1);
    let (provider, begun) = (provider(), begun(&ports, &provider()));
    let http = granting(&id_token(begun.nonce.as_deref()));
    let http = publishing(http);
    let signed_in = finished_kept(&ports, &provider, &http, &coded(&begun), &kept()).unwrap();
    // The account the application keeps for whom the provider names.
    assert_eq!(signed_in.subject(), Some("person-1"));
    let found = overtaken(&ports, "account-7");
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn a_sign_in_whose_keys_are_not_had_is_refused_for_what_kept_them() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let elsewhere = JwkSet::of([
        Jwk::public_of(crypto().public_half(&signing_key()).unwrap())
            .unwrap()
            .with_id("two"),
    ]);
    let sealing = JwkSet::of([elsewhere
        .only()
        .unwrap()
        .clone()
        .with_id("one")
        .with_usage("enc")]);
    let answers = [
        (
            Ok(answer(200, &elsewhere.to_json())),
            SignInRefusal::IdToken {
                refused: TokenError::UnknownKey,
            },
        ),
        (
            Ok(answer(200, &sealing.to_json())),
            SignInRefusal::IdToken {
                refused: TokenError::UnfitKey,
            },
        ),
        (
            Ok(answer(503, "")),
            SignInRefusal::Keys {
                reason: oauth::Reason::Busy,
                code: None,
            },
        ),
        (
            Ok(answer(401, r#"{"error":"invalid_client"}"#)),
            SignInRefusal::Keys {
                reason: oauth::Reason::Refused,
                code: Some("invalid_client".to_owned()),
            },
        ),
        (
            Ok(answer(200, "[]")),
            SignInRefusal::Keys {
                reason: oauth::Reason::Malformed,
                code: None,
            },
        ),
        (Err(UnansweredKind::TimedOut), SignInRefusal::Unreachable),
    ];
    for (answered, refusal) in answers {
        let begun = begun(&ports, &provider);
        let http = granting(&id_token(begun.nonce.as_deref()));
        let http = match answered {
            Ok(answered) => http.answering(Method::Get, KEYS, answered),
            Err(unanswered) => http.failing(Method::Get, KEYS, unanswered),
        };
        assert_eq!(
            finished_kept(&ports, &provider, &http, &coded(&begun), &kept()).unwrap_err(),
            refusal
        );
        http.finish().unwrap();
    }
}

#[test]
fn a_provider_is_asked_for_no_key_of_a_token_that_cannot_pass() {
    let ports = Ports::seeded(1);
    // Rules of another audience than the token's.
    let elsewhere = provider().openid(Rules::new(ISSUER, "another"));
    let begun = begun(&ports, &elsewhere);
    let http = granting(&id_token(begun.nonce.as_deref()));
    assert_eq!(
        finished_kept(&ports, &elsewhere, &http, &coded(&begun), &kept()).unwrap_err(),
        SignInRefusal::IdToken {
            refused: TokenError::WrongAudience
        }
    );
    http.finish().unwrap();
    // Nor where there is no ID token.
    let begun = self::begun(&ports, &provider());
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, granted(None));
    assert_eq!(
        finished_kept(&ports, &provider(), &http, &coded(&begun), &kept()).unwrap_err(),
        SignInRefusal::NoIdToken
    );
    http.finish().unwrap();
    // Nor by a provider of OAuth alone, whose ID token is not looked at.
    let client = oauth::Client::public(CLIENT);
    let alone = Provider::new(client, AUTHORIZE, TOKEN, REDIRECT);
    let begun = self::begun(&ports, &alone);
    let http = granting("not-a-token");
    let signed_in = finished_kept(&ports, &alone, &http, &coded(&begun), &kept()).unwrap();
    assert!(signed_in.id_token().is_none());
    http.finish().unwrap();
}

#[test]
fn a_replayed_answer_finds_its_sign_in_taken() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let id_token = id_token(begun.nonce.as_deref());
    let http = granting(&id_token);
    let callback = coded(&begun);
    finished(&ports, &provider, &http, &callback).unwrap();
    assert_eq!(
        finished(&ports, &provider, &http, &callback).unwrap_err(),
        SignInRefusal::NoFlow
    );
    // The provider was asked once: a replayed code is never exchanged.
    http.finish().unwrap();
}

#[test]
fn an_answer_taken_to_another_browser_finds_no_sign_in() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default();
    let target: Uri = format!("/signed-in?code=code-1&state={}", begun.state)
        .parse()
        .unwrap();
    let elsewhere = Callback::new(&target, &HeaderMap::new());
    assert_eq!(
        finished(&ports, &provider, &http, &elsewhere).unwrap_err(),
        SignInRefusal::NoFlow
    );
    // An attacker's own sign-in, its cookie planted in another browser,
    // is the attacker's flow: the victim's answer is held to its state.
    let attackers = self::begun(&ports, &provider);
    let planted = Callback::new(&target, &carrying(attackers.redirect.cookie()));
    assert_eq!(
        finished(&ports, &provider, &http, &planted).unwrap_err(),
        SignInRefusal::State
    );
    http.finish().unwrap();
}

#[test]
fn an_answer_with_another_state_is_refused_and_ends_the_sign_in() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default();
    let forged = back(&begun, "code=code-1&state=forged");
    assert_eq!(
        finished(&ports, &provider, &http, &forged).unwrap_err(),
        SignInRefusal::State
    );
    let stateless = back(&begun, "code=code-1");
    assert_eq!(
        finished(&ports, &provider, &http, &stateless).unwrap_err(),
        SignInRefusal::NoFlow
    );
    // The right answer after a forged one is too late: the flow was
    // taken by the first.
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::NoFlow
    );
    http.finish().unwrap();
}

#[test]
fn a_provider_that_would_not_sign_the_person_in_is_named_by_its_code() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let http = ScriptedHttp::default();
    let begun = begun(&ports, &provider);
    let denied = back(
        &begun,
        &format!("error=access_denied&state={}", begun.state),
    );
    assert_eq!(
        finished(&ports, &provider, &http, &denied).unwrap_err(),
        SignInRefusal::Denied {
            code: Some("access_denied".to_owned())
        }
    );
    let begun = self::begun(&ports, &provider);
    let codeless = back(&begun, &format!("state={}", begun.state));
    assert_eq!(
        finished(&ports, &provider, &http, &codeless).unwrap_err(),
        SignInRefusal::Callback {
            reason: oauth::Reason::Malformed
        }
    );
    http.finish().unwrap();
}

#[test]
fn a_provider_that_names_itself_is_held_to_its_name() {
    let ports = Ports::seeded(1);
    let provider = provider().issuer(ISSUER);
    let http = ScriptedHttp::default();
    let begun = begun(&ports, &provider);
    let other = back(
        &begun,
        &format!(
            "code=code-1&state={}&iss=https%3A%2F%2Fevil.example",
            begun.state
        ),
    );
    assert_eq!(
        finished(&ports, &provider, &http, &other).unwrap_err(),
        SignInRefusal::Callback {
            reason: oauth::Reason::Issuer
        }
    );
    http.finish().unwrap();
    let begun = self::begun(&ports, &provider);
    let id_token = id_token(begun.nonce.as_deref());
    let http = granting(&id_token);
    let named = back(
        &begun,
        &format!(
            "code=code-1&state={}&iss=https%3A%2F%2Fid.example",
            begun.state
        ),
    );
    assert!(finished(&ports, &provider, &http, &named).is_ok());
    http.finish().unwrap();
}

#[test]
fn a_token_endpoint_that_gives_no_token_is_refused_and_ends_the_sign_in() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let refusals = [
        (
            answer(400, r#"{"error":"invalid_grant"}"#),
            SignInRefusal::Exchange {
                reason: oauth::Reason::Refused,
                code: Some("invalid_grant".to_owned()),
            },
        ),
        (
            answer(200, r#"{"token_type":"Bearer"}"#),
            SignInRefusal::Exchange {
                reason: oauth::Reason::Tokenless,
                code: None,
            },
        ),
        (granted(None), SignInRefusal::NoIdToken),
    ];
    for (answered, refusal) in refusals {
        let begun = begun(&ports, &provider);
        let http = ScriptedHttp::default().answering(Method::Post, TOKEN, answered);
        assert_eq!(
            finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
            refusal
        );
        assert_eq!(
            finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
            SignInRefusal::NoFlow
        );
        http.finish().unwrap();
    }
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default().failing(Method::Post, TOKEN, UnansweredKind::TimedOut);
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::Unreachable
    );
    http.finish().unwrap();
}

#[test]
fn an_id_token_of_another_sign_in_is_refused() {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let replayed = id_token(Some("another-sign-ins-nonce"));
    let http = granting(&replayed);
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::IdToken {
            refused: lunarlight_openid::TokenError::WrongNonce
        }
    );
    http.finish().unwrap();
    let begun = self::begun(&ports, &provider);
    let unnonced = id_token(None);
    let http = granting(&unnonced);
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::IdToken {
            refused: lunarlight_openid::TokenError::WrongNonce
        },
        "a token with no nonce"
    );
    http.finish().unwrap();
}

#[test]
fn a_provider_of_oauth_alone_sends_no_nonce_and_checks_no_id_token() {
    let ports = Ports::seeded(1);
    let client = oauth::Client::public(CLIENT);
    let provider = Provider::new(client, AUTHORIZE, TOKEN, REDIRECT).scope("read:user");
    let begun = begun(&ports, &provider);
    assert_eq!(begun.nonce, None);
    assert_eq!(
        parameter(begun.redirect.url(), "scope").unwrap(),
        "read%3Auser"
    );
    let http = ScriptedHttp::default().answering(Method::Post, TOKEN, granted(None));
    let signed_in = finished(&ports, &provider, &http, &coded(&begun)).unwrap();
    assert!(signed_in.id_token().is_none());
    assert_eq!(signed_in.subject(), None);
    http.finish().unwrap();
    // With no scope at all, none is asked for.
    let bare = Provider::new(oauth::Client::public(CLIENT), AUTHORIZE, TOKEN, REDIRECT);
    assert_eq!(
        parameter(self::begun(&ports, &bare).redirect.url(), "scope"),
        None
    );
}

#[test]
fn the_scope_an_openid_sign_in_asks_for_names_openid_once() {
    let rules = || Rules::new(ISSUER, CLIENT);
    let client = || oauth::Client::public(CLIENT);
    let provider = || Provider::new(client(), AUTHORIZE, TOKEN, REDIRECT);
    assert_eq!(
        provider().openid(rules()).asked_scope().as_deref(),
        Some("openid")
    );
    assert_eq!(
        provider()
            .scope("profile openid")
            .openid(rules())
            .asked_scope()
            .as_deref(),
        Some("profile openid")
    );
    assert_eq!(
        provider()
            .scope("email")
            .openid(rules())
            .asked_scope()
            .as_deref(),
        Some("openid email")
    );
    assert_eq!(
        provider().scope("email").asked_scope().as_deref(),
        Some("email")
    );
    assert_eq!(provider().asked_scope(), None);
}

#[test]
fn a_sign_in_whose_time_is_up_is_refused() {
    let ports = Ports::seeded(1);
    let provider = provider().lasts(Duration::from_secs(120));
    let begun = begun(&ports, &provider);
    assert_eq!(begun.redirect.cookie().max_age_seconds(), Some(120));
    ports.later(120);
    let http = ScriptedHttp::default();
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::FlowExpired
    );
    http.finish().unwrap();
}

#[test]
fn a_sign_in_is_named_and_kept_as_the_application_says() {
    let ports = Ports::seeded(1);
    let provider = provider().cookie("__Host-login").unwrap().prefix("notes");
    let begun = begun(&ports, &provider);
    assert_eq!(begun.redirect.cookie().name(), "__Host-login");
    assert_eq!(run(ports.kv.list(&["notes".to_owned()])).unwrap().len(), 1);
    assert_eq!(
        self::provider().cookie("no good").unwrap_err(),
        SignInRefusal::Setting {
            what: "flow's cookie"
        }
    );
}

#[test]
fn no_sign_in_is_begun_without_a_client_an_endpoint_or_random_bytes() {
    let ports = Ports::seeded(1);
    let unnamed = Provider::new(oauth::Client::unnamed(), AUTHORIZE, TOKEN, REDIRECT);
    assert_eq!(
        run(unnamed.begin(&ports.kv, &ports.random, &ports.clock, None)).unwrap_err(),
        SignInRefusal::Setting {
            what: "provider's client"
        }
    );
    let client = oauth::Client::public(CLIENT);
    // Nor is one in plain `http`, or one written with a byte outside
    // visible ASCII, which no header can hold.
    for endpoint in ["http://id.example/a", "https://id.example/connexion-é"] {
        let refused = Provider::new(client.clone(), endpoint, TOKEN, REDIRECT);
        assert_eq!(
            run(refused.begin(&ports.kv, &ports.random, &ports.clock, None)).unwrap_err(),
            SignInRefusal::Setting {
                what: "provider's authorization endpoint"
            },
            "{endpoint}"
        );
    }
    for drawn in [0, 32, 64] {
        let random = FakeRandom::of(vec![9; drawn]);
        assert_eq!(
            run(provider().begin(&ports.kv, &random, &ports.clock, None)).unwrap_err(),
            SignInRefusal::Unrandom,
            "{drawn} bytes"
        );
    }
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_redirect_is_see_other_with_its_cookie_and_nothing_logged() {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, &provider());
    let response = begun.redirect.response().unwrap();
    assert_eq!(response.body(), b"");
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let location = &response.headers()[LOCATION];
    assert_eq!(location.to_str().unwrap(), begun.redirect.url().expose());
    assert!(location.is_sensitive());
    let set = &response.headers()[SET_COOKIE];
    assert_eq!(set.to_str().unwrap(), written(begun.redirect.cookie()));
    assert!(set.is_sensitive());
}

#[test]
fn a_token_is_revoked_at_the_providers_endpoint() {
    let provider = provider().revocation(REVOKE);
    let refresh = Secret::new("refresh-1".to_owned());
    let http = ScriptedHttp::default().answering(Method::Post, REVOKE, answer(200, ""));
    run(provider.revoke(&http, &refresh, Some("refresh_token"))).unwrap();
    let body = String::from_utf8(http.sent()[0].body.clone()).unwrap();
    assert!(body.contains("token=refresh-1"));
    assert!(body.contains("token_type_hint=refresh_token"));
    http.finish().unwrap();
    let http = ScriptedHttp::default().answering(
        Method::Post,
        REVOKE,
        answer(400, r#"{"error":"unsupported_token_type"}"#),
    );
    assert_eq!(
        run(provider.revoke(&http, &refresh, None)).unwrap_err(),
        SignInRefusal::Exchange {
            reason: oauth::Reason::Refused,
            code: Some("unsupported_token_type".to_owned()),
        }
    );
    http.finish().unwrap();
    let http = ScriptedHttp::default().failing(Method::Post, REVOKE, UnansweredKind::Refused);
    assert_eq!(
        run(provider.revoke(&http, &refresh, None)).unwrap_err(),
        SignInRefusal::Unreachable
    );
    http.finish().unwrap();
    let setting = SignInRefusal::Setting {
        what: "provider's revocation endpoint",
    };
    let none = ScriptedHttp::default();
    assert_eq!(
        run(self::provider().revoke(&none, &refresh, None)).unwrap_err(),
        setting
    );
    let plain = self::provider().revocation("http://id.example/revoke");
    assert_eq!(
        run(plain.revoke(&none, &refresh, None)).unwrap_err(),
        setting
    );
    none.finish().unwrap();
}

#[test]
fn a_token_endpoint_no_credential_is_sent_to_is_the_applications_fault() {
    let ports = Ports::seeded(1);
    let client = oauth::Client::basic(CLIENT, Secret::new("client-secret".to_owned()));
    let provider = Provider::new(client, AUTHORIZE, "http://id.example/token", REDIRECT);
    let begun = begun(&ports, &provider);
    let http = ScriptedHttp::default();
    assert_eq!(
        finished(&ports, &provider, &http, &coded(&begun)).unwrap_err(),
        SignInRefusal::Setting {
            what: "provider's token endpoint"
        }
    );
    http.finish().unwrap();
}

#[test]
fn a_provider_shows_its_endpoints_by_their_parts_and_no_client_secret() {
    let shown = format!("{:?}", provider());
    assert!(shown.starts_with("Provider { client: "), "{shown}");
    assert!(shown.contains(&format!("exchange: {TOKEN:?}")), "{shown}");
    assert!(!shown.contains("client-secret"), "{shown}");
}

mod limited;
