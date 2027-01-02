use jiff::Timestamp;
use lunarlight_crypto::{CryptoError, PublicKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::decode_base64url;
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::exchange::{header, response};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock};
use serde_json::{Value, json};

use super::super::tests::{key, now};
use super::*;
use crate::AGENT;

const API: &str = "https://api.github.com";
const REPOSITORY: &str = "https://api.github.com/repos/acme/app/installation";
const SEVEN: &str = "https://api.github.com/app/installations/7/access_tokens";
const EIGHT: &str = "https://api.github.com/app/installations/8/access_tokens";
const RATE: &str = "https://api.github.com/rate_limit";

fn signer() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

fn reading() -> Narrowing {
    Narrowing::new()
        .repository("app")
        .permission("contents", "read")
}

fn minting(installed: Installed<'_>) -> Minting {
    Api::github()
        .minting(App::new("Iv23liABCDEF"), key(), installed)
        .unwrap()
}

/// GitHub's answer of an installation numbered `id`.
fn installed(id: u64) -> Response {
    response(200, &[], json!({ "id": id }).to_string())
}

/// GitHub's answer of the token `named`, whose one permission is `contents`
/// at `level`.
fn minted(named: &str, level: &str) -> Response {
    let token = json!({
        "token": named, "expires_at": "2026-11-16T13:00:00Z",
        "permissions": { "contents": level, "metadata": "read" },
        "repository_selection": "selected",
        "repositories": [{ "id": 1, "name": "app", "full_name": "acme/app" }],
    });
    response(201, &[], token.to_string())
}

fn clock() -> StoppedClock {
    StoppedClock::at("2026-11-16T12:00:00Z".parse::<Timestamp>().unwrap())
}

/// The token `lent` is, as a header carries it.
fn bearer(lent: &Lent) -> String {
    let api = Api::github().token(lent.token().clone()).unwrap();
    let request = api.asking(Method::Get, "/rate_limit").unwrap();
    header(&request, "Authorization").unwrap()
}

/// The claims of the JWT `request` carries.
fn claims(request: &Request) -> Value {
    let jwt = header(request, "Authorization").unwrap();
    let claims = jwt.split('.').nth(1).unwrap();
    serde_json::from_slice(&decode_base64url(claims).unwrap()).unwrap()
}

#[test]
fn a_token_is_made_of_the_installation_looked_up_once() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, REPOSITORY, installed(7))
        .answering(Method::Post, SEVEN, minted("ghs_one", "read"))
        .answering(Method::Post, SEVEN, minted("ghs_two", "read"));
    let tokens = minting(Installed::Repository("acme/app"))
        .narrowed(reading())
        .unwrap()
        .through(&http, signer(), clock());
    let lent = now(tokens.token()).unwrap();
    assert_eq!(bearer(&lent), "Bearer ghs_one");
    assert_eq!(
        lent.ends().map(|ends| ends.to_string()).as_deref(),
        Some("2026-11-16T13:00:00Z")
    );
    assert_eq!(bearer(&now(tokens.token()).unwrap()), "Bearer ghs_two");
    let sent = http.sent();
    assert_eq!(sent.len(), 3);
    let at = "2026-11-16T12:00:00Z".parse::<Timestamp>().unwrap();
    for request in &sent {
        assert_eq!(
            claims(request),
            json!({
                "iat": at.as_second() - 60, "exp": at.as_second() + 540, "iss": "Iv23liABCDEF",
            })
        );
        assert_eq!(header(request, "User-Agent").as_deref(), Some(AGENT));
    }
    let asked: Value = serde_json::from_slice(&sent[1].body).unwrap();
    assert_eq!(
        asked,
        json!({ "repositories": ["app"], "permissions": { "contents": "read" } })
    );
    http.finish().unwrap();
}

#[test]
fn an_installation_is_found_wherever_it_is_named() {
    for (place, urls) in [
        (Installed::Id(7), &[][..]),
        (
            Installed::Organization("acme"),
            &["https://api.github.com/orgs/acme/installation"],
        ),
        (
            Installed::User("ada"),
            &["https://api.github.com/users/ada/installation"],
        ),
        (
            Installed::Owner("ada"),
            &["https://api.github.com/orgs/ada/installation"],
        ),
    ] {
        let http = urls.iter().fold(ScriptedHttp::default(), |http, url| {
            http.answering(Method::Get, *url, installed(7))
        });
        let http = http.answering(Method::Post, SEVEN, minted("ghs_one", "write"));
        // Nothing narrowed, any token is within it.
        let tokens = minting(place).through(&http, signer(), clock());
        assert_eq!(bearer(&now(tokens.token()).unwrap()), "Bearer ghs_one");
        http.finish().unwrap();
    }
}

#[test]
fn an_app_installed_nowhere_has_no_token() {
    let http = ScriptedHttp::default().answering(Method::Get, REPOSITORY, response(404, &[], "{}"));
    let tokens = minting(Installed::Repository("acme/app")).through(&http, signer(), clock());
    let refused = now(tokens.token()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Missing);
    http.finish().unwrap();
}

#[test]
fn an_app_installed_again_is_looked_up_anew_once() {
    let gone = || response(404, &[], r#"{"message":"Not Found"}"#);
    let http = ScriptedHttp::default()
        .answering(Method::Get, REPOSITORY, installed(7))
        .answering(Method::Post, SEVEN, minted("ghs_one", "read"))
        .answering(Method::Post, SEVEN, gone())
        .answering(Method::Get, REPOSITORY, installed(8))
        .answering(Method::Post, EIGHT, minted("ghs_two", "read"))
        .answering(Method::Post, EIGHT, gone())
        .answering(Method::Get, REPOSITORY, installed(8))
        .answering(Method::Post, EIGHT, gone());
    let tokens = minting(Installed::Repository("acme/app")).through(&http, signer(), clock());
    assert_eq!(bearer(&now(tokens.token()).unwrap()), "Bearer ghs_one");
    assert_eq!(bearer(&now(tokens.token()).unwrap()), "Bearer ghs_two");
    let refused = now(tokens.token()).unwrap_err();
    assert_eq!(refused.status(), Some(404));
    http.finish().unwrap();
    // One just looked up, or named by its id, is not looked up again.
    for (place, lookups) in [
        (Installed::Repository("acme/app"), 1),
        (Installed::Id(7), 0),
    ] {
        let http = (0..lookups).fold(ScriptedHttp::default(), |http, _| {
            http.answering(Method::Get, REPOSITORY, installed(7))
        });
        let http = http.answering(Method::Post, SEVEN, gone());
        let tokens = minting(place).through(&http, signer(), clock());
        assert_eq!(now(tokens.token()).unwrap_err().status(), Some(404));
        http.finish().unwrap();
    }
}

#[test]
fn a_token_that_reaches_more_than_was_asked_is_revoked_and_not_lent() {
    let revoked = format!("{API}/installation/token");
    for answer in [
        Ok(response(204, &[], "")),
        Err(lunarlight_http::UnansweredKind::TimedOut),
    ] {
        let http = ScriptedHttp::default().answering(Method::Post, SEVEN, minted("ghs_w", "write"));
        let http = match answer {
            Ok(done) => http.answering(Method::Delete, &*revoked, done),
            Err(kind) => http.failing(Method::Delete, &*revoked, kind),
        };
        let tokens = minting(Installed::Id(7))
            .narrowed(reading())
            .unwrap()
            .through(&http, signer(), clock());
        assert_eq!(now(tokens.token()).unwrap_err().reason(), Kind::NoToken);
        assert_eq!(
            header(&http.sent()[1], "Authorization").as_deref(),
            Some("Bearer ghs_w")
        );
        http.finish().unwrap();
    }
}

#[test]
fn the_jwt_and_each_token_go_to_the_host_of_the_api_alone() {
    for (api, own, other) in [
        (
            Api::github(),
            "https://api.github.com/elsewhere",
            "https://evil.example/",
        ),
        (
            Api::at(crate::Forge::GitHub, "https://ghe.example:8443/api/v3").unwrap(),
            "https://ghe.example/x",
            "https://api.github.com/",
        ),
        (
            Api::at_allowing_http(crate::Forge::GitHub, "http://127.0.0.1:3000/api/v3").unwrap(),
            "http://127.0.0.1:3000/x",
            "http://127.0.0.2:3000/x",
        ),
    ] {
        let url = format!("{}/app/installations/7/access_tokens", api.base());
        let http = ScriptedHttp::default().answering(Method::Post, url, minted("ghs_one", "read"));
        let minting = api.minting(App::new("1"), key(), Installed::Id(7)).unwrap();
        let tokens = minting.through(&http, signer(), clock());
        let lent = now(tokens.token()).unwrap();
        let carrying = api.token(lent.token().clone()).unwrap();
        let asked = carrying.asking(Method::Get, "/rate_limit").unwrap();
        for request in [&http.sent()[0], &asked] {
            assert_eq!(request.misdirected(), None);
            assert_eq!(request.misdirected_to(&SecretText::plain(own)), None);
            let refused = request.misdirected_to(&SecretText::plain(other));
            assert!(refused.is_some(), "{other}");
        }
        http.finish().unwrap();
    }
    // Over https, neither is sent in the clear.
    let tokens = minting(Installed::Id(7));
    assert!(!tokens.bound.takes_plain());
}

#[test]
fn nothing_shows_the_key_the_jwt_or_a_token() {
    let jwt = now(App::new("Iv23liABCDEF").sign(
        &signer(),
        SigningKey::Private(&key()),
        "2026-11-16T12:00:00Z".parse().unwrap(),
    ));
    let jwt = jwt.unwrap().expose().clone();
    let echoed = json!({ "message": format!("cannot decode {jwt}") }).to_string();
    let http = ScriptedHttp::default()
        .answering(Method::Post, SEVEN, minted("ghs_secret", "read"))
        .answering(Method::Post, SEVEN, response(401, &[], echoed));
    let tokens = minting(Installed::Id(7)).through(&http, signer(), clock());
    let lent = now(tokens.token()).unwrap();
    let refused = now(tokens.token()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unauthorized);
    let der = lunarlight_encoding::encode_base64(key().pkcs8_der().expose());
    let signature = jwt.rsplit('.').next().unwrap();
    for shown in [
        format!("{tokens:?}"),
        format!("{lent:?}"),
        format!("{refused:?}"),
        refused.to_string(),
    ] {
        assert!(!shown.contains("ghs_secret"), "{shown}");
        assert!(!shown.contains(&signature[..12]), "{shown}");
        assert!(!shown.contains(&der[40..60]), "{shown}");
    }
    assert!(format!("{tokens:?}").starts_with("InstallationTokens { minting: Minting {"));
    http.finish().unwrap();
}

#[test]
fn what_cannot_make_a_token_is_refused_before_anything_is_sent() {
    let refused = |made: Result<Minting, Error>| made.map(|_| ()).unwrap_err().reason();
    let app = || App::new("1");
    let github = Api::github();
    for other in [Api::gitlab(), Api::codeberg()] {
        let made = other.minting(app(), key(), Installed::Id(7));
        assert_eq!(refused(made), Kind::Unsupported);
    }
    let unnamed = github.minting(App::new(""), key(), Installed::Id(7));
    assert_eq!(refused(unnamed), Kind::Empty);
    let path = github.minting(app(), key(), Installed::Repository("app"));
    assert_eq!(refused(path), Kind::BadRepository);
    let ed25519 = PrivateKey::from_ed25519(&Secret::new(vec![5; 32])).unwrap();
    let signing = github.minting(app(), ed25519, Installed::Id(7));
    assert_eq!(refused(signing), Kind::Unsigned);
    let narrowed = minting(Installed::Id(7)).narrowed(Narrowing::new().repository("a/b"));
    assert_eq!(refused(narrowed), Kind::BadName);
}

/// A signer that waits once before it signs, as a remote one does.
struct Slow(RustCrypto<FakeRandom>);

impl Signer for Slow {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        lunarlight_testkit::a_turn().await;
        self.0.sign(algorithm, key, message).await
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        self.0.public(key).await
    }
}

#[test]
fn several_requests_at_once_are_sent_with_one_token() {
    let http = ScriptedHttp::default()
        .answering(Method::Post, SEVEN, minted("ghs_one", "read"))
        .answering(Method::Get, RATE, response(200, &[], "{}"))
        .answering(Method::Get, RATE, response(200, &[], "{}"));
    let api = Api::github();
    let clock = clock();
    let tokens = minting(Installed::Id(7)).through(&http, Slow(signer()), &clock);
    let client = api.renewing(&http, tokens, &clock);
    let asking = || client.send(api.asking(Method::Get, "/rate_limit").unwrap());
    let (mut one, mut other) = (Box::pin(asking()), Box::pin(asking()));
    let waker = std::task::Waker::noop();
    assert!(lunarlight_testkit::poll_with(one.as_mut(), waker).is_pending());
    assert!(lunarlight_testkit::poll_with(other.as_mut(), waker).is_pending());
    now(one).unwrap();
    now(other).unwrap();
    let sent = http.sent();
    let carried: Vec<_> = sent
        .iter()
        .skip(1)
        .map(|request| header(request, "Authorization").unwrap())
        .collect();
    assert_eq!(carried, ["Bearer ghs_one"; 2]);
    http.finish().unwrap();
}
