use std::future::Future;

use lunarlight_crypto::{CryptoError, PrivateKey, SharedKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::{decode_base64, decode_base64url};
use lunarlight_testkit::FakeRandom;
use serde_json::{Value, json};

use super::*;
use crate::Token;
use crate::testing::{answered, asked, first, shown};

/// RFC 7515's RSA key of appendix A.2, in the PKCS#1 a GitHub App's
/// private key is written in.
const KEY: &str = "MIIEowIBAAKCAQEAofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd/wWJcyQoTbji9k0l8W26mPddxHmfHQp+Vaw+4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL+yRT+SFd2lZS+pCgNMsD1W/YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb/7OMg0LOL+bSf63kpaSHSXndS5z5rexMdbBYUsLA9e+KXBdQOS+UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6/I5IhlJH7aGhyxXFvUK+DWNmoudF8NAco9/h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQIDAQABAoIBABKucaRpzQorw35SbEUAVx8dYXUdZOlJcHtiWQ+dC6V8ljxAHj/PLyzTveyI5QO/xkObCyjIL303l2cfUhPu2MFaJdjVzqACXuOrLot/eSFvxjvqVidTtAZExqFRJ9mylUVAoLvhowVWmC1On95fZCXxTUtxNEG1Xcc7m0rtzJKs45J+N/V9DP1edYH6USyPSWGp6wuA+KgHRnKKVf9GRx80JQY7nVNkL17eHoTWEwga+lwi0FEoW9Y7lDtWXYmKBWhUE+U8PGxlJf8f40493HDw1WRQ/aSLoS4QTp3rn7gYgeHEvfJdkkf0UMhlknlo53M09EFPdadQ4TlUbjqKc50CgYEA4BzEEOtIpmVdVEZNCqS7baC4crd0pqnRH/5IB3jw3bcxGn6QLvnEtfdUdiYrqBdss1l58BQ3KhooKeQTa9AB0Hw/Py5PJdTJNPY8cQn7ouZ2KKDcmnPGBY5t7yLc1QlQ5xHdwW1VhvKn+nXqhJTBgIPgtldC+KDV5z+y2XDwGUcCgYEAuQPEfgmVtjL0Uyyx88GZFF1fOunH3+7cepKmtH4pxhtCoHqpWmT8YAmZxaewHgHAjLYsp1ZSe7zFYHj7C6ul7TjeLQeZD/YwD66t62wDmpe/HlB+TnBA+njbglfIsRLtXlnDzQkv5dTltRJ11BKBBypeeF6689rjcJIDEz9RWdcCgYAHAp9XcCSrn8wVkMVkKdb7DOX4IKjzdahm+ctDAJN4O/y7OW5FKebvUjdAIt2GuoTZ71iTG+7F0F+lP88jtjP4U4qe7VHoewl4MKOfXZKTe+YCS1XbNvfgwJ3Ltyl1OH9hWvu2yza7q+d5PCsDzqtm27kxuvULVeya+TEdAB1ijQKBgQCH/3r6YrVH/uCWGy6bzV1nGNOdjKc9tmkfOJmN54dxdixdpozCQ6U4OxZrsj3FcOhHBsqAHvX2uuYjagqvo3cOj1TRqNocX40omfCCMx3bD1yPPf/6TI2XECva/ggqEY2mYzmIiA5LVVmc5nrybr+lssFKneeyxN2Wq93S0iJMdQKBgCGHewxzoa1r8ZMD0LETNrToK423K377UCYqXfg5XMclbrjPbEC3YI1ZNqMtuhdBJqUnBi6tjKMF+34Xf0CUN8ncuXGO2CAYvO8PdyCixHX52ybaDjy1FtCE6yUXjoKNXKvUm7MWGsAYH6f4IegOetN5NvmUMFStCSkh7ixZLkN1";

const API: &str = "https://api.github.com";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

pub(super) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}

pub(super) fn key() -> PrivateKey {
    PrivateKey::from_pkcs1(&Secret::new(decode_base64(KEY).unwrap())).unwrap()
}

/// The claims the signing input `input` holds.
fn claims_of(input: &str) -> Value {
    let (_, claims) = input.split_once('.').unwrap();
    serde_json::from_slice(&decode_base64url(claims).unwrap()).unwrap()
}

/// GitHub's API, carrying the app's JWT.
fn asserted() -> Api {
    Api::github()
        .token(Token::Access(Secret::new(
            "header.claims.signature".to_owned(),
        )))
        .unwrap()
}

#[test]
fn an_app_asserts_itself_with_an_rs256_jwt_issued_a_minute_back_for_nine_minutes() {
    let now = at("2026-11-16T12:00:00Z");
    let input = App::new("Iv23liABCDEF").signing_input(now).unwrap();
    let (header, claims) = input.split_once('.').unwrap();
    assert_eq!(
        decode_base64url(header).unwrap(),
        br#"{"alg":"RS256","typ":"JWT"}"#
    );
    assert_eq!(
        String::from_utf8(decode_base64url(claims).unwrap()).unwrap(),
        format!(
            r#"{{"iat":{},"exp":{},"iss":"Iv23liABCDEF"}}"#,
            now.as_second() - 60,
            now.as_second() + 540
        )
    );
    let app = App::new("Iv23liABCDEF");
    assert_eq!((app.issuer(), app.lasts()), ("Iv23liABCDEF", APP_JWT_LASTS));
}

#[test]
fn a_jwt_lasts_whole_seconds_up_to_ten_minutes() {
    let now = at("2026-11-16T12:00:00.750Z");
    let exp = |lasts: Duration| {
        let input = App::new("1").lasting(lasts).signing_input(now).unwrap();
        claims_of(&input)["exp"].as_i64().unwrap() - now.as_second()
    };
    assert_eq!(exp(Duration::from_secs(120)), 120);
    assert_eq!(exp(Duration::from_millis(120_900)), 120);
    assert_eq!(exp(Duration::from_secs(3600)), 600);
    assert_eq!(exp(Duration::ZERO), 1);
    assert_eq!(App::new("1").lasting(Duration::MAX).lasts(), MOST_APP_JWT);
    // Half a second before 1970 is in the last second before it.
    let before = App::new("1")
        .signing_input(at("1969-12-31T23:59:59.5Z"))
        .unwrap();
    assert_eq!(claims_of(&before)["iat"], json!(-61));
}

#[test]
fn an_app_without_an_issuer_or_at_the_ends_of_time_is_refused() {
    let refused = |app: &App, at: Timestamp| app.signing_input(at).unwrap_err().reason();
    assert_eq!(
        refused(&App::new(""), at("2026-01-01T00:00:00Z")),
        Kind::Empty
    );
    assert_eq!(refused(&App::new("1"), Timestamp::MIN), Kind::Unsigned);
    assert_eq!(refused(&App::new("1"), Timestamp::MAX), Kind::Unsigned);
    let edge = Timestamp::from_second(Timestamp::MIN.as_second() + 60).unwrap();
    assert!(App::new("1").signing_input(edge).is_ok());
    let error = App::new("1").signing_input(Timestamp::MAX).unwrap_err();
    assert_eq!(error.crypto(), None);
    assert_eq!(error.to_string(), "the app's JWT could not be signed");
}

#[test]
fn the_jwt_is_signed_with_the_app_s_key_as_openssl_signs_it() {
    let key = key();
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let jwt = now(App::new("Iv23liABCDEF").sign(
        &signer,
        SigningKey::Private(&key),
        at("2026-11-16T12:00:00Z"),
    ))
    .unwrap();
    // The signing input, and its signature as `openssl dgst -sha256 -sign` makes it.
    assert_eq!(
        *jwt.expose(),
        ["eyJ", "hbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9.eyJpYXQiOjE3OTQ4MzAzNDAsImV4cCI6MTc5NDgzMDk0MCwiaXNzIjoiSXYyM2xpQUJDREVGIn0.MMpbuLlRprSqBDY0oX7CVox0A8E_vle2Vs352LASw9Q37sOovtyx5ij-ZLKZKv8CcBcnGzvUIb64YNm8AFPzMCkZVnNROWcFexrJr0UA1M2-i689htkTkFMhRB3G7kiVy7qwm3uGr7udoDlP-DHNY_QKQC2tEKDXSznwNaWnnKWbrhYJOuvIWiMss_USyp1Dv7AtlqejyX92Wny_YO0bnuORgV1YaHlBdG7PiZKGnRZKxVk96m7HgTT_QxoY1DSgqaJVcNoq9lTEn8ZT4bwJsRmnEIbb3Z2oVS2cJrDyqttiijFWdnHJ-ROECQV3mXqeYHgPRhuT0CNGNGhmzUa8YQ"].concat()
    );
    assert!(!format!("{jwt:?}").contains("eyJ"));
}

#[test]
fn a_key_the_signer_refuses_signs_nothing_and_says_why() {
    let shared = SharedKey::new(Secret::new(vec![7; 32])).unwrap();
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let error = now(App::new("1").sign(
        &signer,
        SigningKey::Shared(&shared),
        at("2026-01-01T00:00:00Z"),
    ))
    .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsigned);
    assert!(matches!(error.crypto(), Some(CryptoError::WrongKey { .. })));
    assert!(
        error
            .to_string()
            .starts_with("the app's JWT could not be signed: ")
    );
    let key = key();
    let empty = now(App::new("").sign(&signer, SigningKey::Private(&key), Timestamp::UNIX_EPOCH));
    assert_eq!(empty.unwrap_err().reason(), Kind::Empty);
}

#[test]
fn an_installation_is_looked_up_where_it_is_installed() {
    let url = |installed| {
        first(asserted().installation(installed).unwrap())
            .url
            .expose()
            .to_string()
    };
    assert_eq!(
        url(Installed::Id(42)),
        format!("{API}/app/installations/42")
    );
    assert_eq!(
        url(Installed::Repository("cli/cli")),
        format!("{API}/repos/cli/cli/installation")
    );
    assert_eq!(
        url(Installed::Organization("acme")),
        format!("{API}/orgs/acme/installation")
    );
    assert_eq!(
        url(Installed::User("a b")),
        format!("{API}/users/a%20b/installation")
    );
    assert_eq!(
        url(Installed::Owner("acme")),
        format!("{API}/orgs/acme/installation")
    );
    let request = first(asserted().installation(Installed::Id(1)).unwrap());
    assert_eq!(request.method, Method::Get);
    assert!(request.headers.iter().any(|(name, value)| {
        name == "Authorization" && value.expose().as_str() == "Bearer header.claims.signature"
    }));
}

#[test]
fn an_owner_s_installation_is_asked_of_the_organization_then_the_user() {
    let installation = json!({ "id": 42, "app_id": 7 }).to_string();
    let (urls, found) = asked(
        asserted()
            .installation(Installed::Owner("octocat"))
            .unwrap(),
        &[(404, "{}"), (200, &installation)],
    );
    assert_eq!(
        urls,
        [
            format!("GET {API}/orgs/octocat/installation"),
            format!("GET {API}/users/octocat/installation"),
        ]
    );
    let found = found.unwrap().unwrap();
    assert_eq!((found.id(), found.app()), (42, Some(7)));
    let (urls, none) = asked(
        asserted()
            .installation(Installed::Owner("octocat"))
            .unwrap(),
        &[(404, "{}"), (404, "{}")],
    );
    assert_eq!(urls.len(), 2);
    assert_eq!(none.unwrap(), None);
    for installed in [
        Installed::Id(1),
        Installed::Organization("o"),
        Installed::User("u"),
    ] {
        let (urls, none) = asked(asserted().installation(installed).unwrap(), &[(404, "{}")]);
        assert_eq!((urls.len(), none.unwrap()), (1, None));
    }
    // Started again, the lookup asks the organization again.
    let mut flow = asserted().installation(Installed::Owner("o")).unwrap();
    flow.start();
    assert!(matches!(
        flow.answer(lunarlight_testkit::exchange::response(404, &[], "{}")),
        Ok(Step::Send(_))
    ));
    assert!(
        flow.start()
            .url
            .expose()
            .as_str()
            .ends_with("/orgs/o/installation")
    );
    assert!(matches!(
        flow.answer(lunarlight_testkit::exchange::response(404, &[], "{}")),
        Ok(Step::Send(_))
    ));
}

#[test]
fn an_installation_is_read_as_github_writes_it() {
    let body = json!({
        "id": 1,
        "account": { "login": "octocat", "type": "User" },
        "app_id": 1,
        "target_type": "Organization",
        "permissions": { "metadata": "read", "contents": "read", "checks": "write" },
        "repository_selection": "selected",
        "suspended_at": null,
    });
    let found = answered(
        asserted().installation(Installed::Id(1)).unwrap(),
        200,
        &body.to_string(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(found.account().map(Account::login), Some("octocat"));
    assert_eq!(found.enterprise(), None);
    assert_eq!(
        (found.target(), found.selection()),
        (Some("Organization"), Some("selected"))
    );
    assert_eq!(
        found.permissions(),
        [
            ("checks".to_owned(), "write".to_owned()),
            ("contents".to_owned(), "read".to_owned()),
            ("metadata".to_owned(), "read".to_owned()),
        ]
    );
    assert_eq!(found.suspended(), None);
    let bare = answered(
        asserted().installation(Installed::Id(1)).unwrap(),
        200,
        r#"{"id":3,"suspended_at":"2026-01-02T03:04:05Z"}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        (bare.app(), bare.account(), bare.target(), bare.selection()),
        (None, None, None, None)
    );
    assert_eq!(bare.enterprise(), None);
    assert_eq!(bare.permissions(), []);
    assert_eq!(bare.suspended(), Some(at("2026-01-02T03:04:05Z")));
    let named = r#"{"id":1,"permissions":{"é":"read","z":"write","a":"read","a":"write"}}"#;
    let twice = answered(
        asserted().installation(Installed::Id(1)).unwrap(),
        200,
        named,
    )
    .unwrap()
    .unwrap();
    let levels: Vec<(&str, &str)> = twice
        .permissions()
        .iter()
        .map(|(name, level)| (name.as_str(), level.as_str()))
        .collect();
    assert_eq!(levels, [("a", "write"), ("z", "write"), ("é", "read")]);
    for (status, body, kind) in [
        (200, r#"{"id":"x"}"#, Kind::Malformed),
        (200, r#"{"id":1,"account":{"id":42}}"#, Kind::Malformed),
        (
            200,
            r#"{"id":1,"permissions":{"contents":1}}"#,
            Kind::Malformed,
        ),
        (200, r#"{"id":1,"permissions":null}"#, Kind::Malformed),
        (
            200,
            r#"{"id":1,"suspended_at":"yesterday"}"#,
            Kind::Malformed,
        ),
        (200, "[]", Kind::Malformed),
        (
            401,
            r#"{"message":"A JSON web token could not be decoded"}"#,
            Kind::Unauthorized,
        ),
        (403, "{}", Kind::Forbidden),
    ] {
        let flow = asserted()
            .installation(Installed::Repository("o/r"))
            .unwrap();
        assert_eq!(
            answered(flow, status, body).unwrap_err().reason(),
            kind,
            "{status} {body}"
        );
    }
}

#[test]
fn an_installation_on_an_enterprise_names_it_and_no_account() {
    let enterprise = answered(
        asserted().installation(Installed::Id(1)).unwrap(),
        200,
        r#"{"id":4,"app_id":2,"target_type":"Enterprise","account":{"id":42,"slug":"octo-business"}}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!((enterprise.id(), enterprise.app()), (4, Some(2)));
    assert_eq!(enterprise.account(), None);
    assert_eq!(
        enterprise.enterprise().map(Enterprise::slug),
        Some("octo-business")
    );
}

#[test]
fn an_installation_is_asked_of_github_alone_by_names_it_reads() {
    for api in [Api::gitlab(), Api::codeberg()] {
        assert_eq!(
            api.installation(Installed::Id(1)).unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            api.installation_token(1, &Narrowing::new())
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
        assert_eq!(
            api.revoke_installation_token().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    let refused = |installed| asserted().installation(installed).unwrap_err().reason();
    assert_eq!(refused(Installed::Id(1 << 53)), Kind::BadName);
    assert_eq!(refused(Installed::Repository("o")), Kind::BadRepository);
    for login in ["", ".", ".."] {
        assert_eq!(refused(Installed::Organization(login)), Kind::BadName);
        assert_eq!(refused(Installed::User(login)), Kind::BadName);
        assert_eq!(refused(Installed::Owner(login)), Kind::BadName);
    }
    assert!(
        asserted()
            .installation(Installed::Id((1 << 53) - 1))
            .is_ok()
    );
}

/// The body a token is asked for with, narrowed as `narrowing` says.
fn body(narrowing: &Narrowing) -> Value {
    shown(&first(asserted().installation_token(9, narrowing).unwrap())).1
}

#[test]
fn a_token_is_asked_for_narrowed_or_whole() {
    let whole = first(asserted().installation_token(9, &Narrowing::new()).unwrap());
    assert_eq!(whole.method, Method::Post);
    assert_eq!(
        shown(&whole),
        (
            format!("{API}/app/installations/9/access_tokens"),
            Value::Null
        )
    );
    assert!(!whole.headers.iter().any(|(name, _)| name == "Content-Type"));
    let narrowing = Narrowing::new()
        .repository("Hello-World")
        .repository_id(1_296_269)
        .permission("issues", "write")
        .permission("contents", "read");
    assert!(!narrowing.whole() && Narrowing::default().whole());
    let request = first(asserted().installation_token(9, &narrowing).unwrap());
    assert_eq!(
        String::from_utf8(request.body.clone()).unwrap(),
        r#"{"repositories":["Hello-World"],"repository_ids":[1296269],"permissions":{"issues":"write","contents":"read"}}"#
    );
    assert!(request.headers.iter().any(|(name, value)| {
        name == "Content-Type" && value.expose().as_str() == "application/json"
    }));
    assert_eq!(
        body(&Narrowing::new().repository_id(3)),
        json!({ "repository_ids": [3] })
    );
    assert_eq!(
        body(&Narrowing::new().permission("actions", "write")),
        json!({ "permissions": { "actions": "write" } })
    );
    // Permissions are asked for in the order they are named, a name that
    // reads as a number among them.
    let numbered = Narrowing::new()
        .permission("2", "read")
        .permission("10", "write")
        .permission("1", "read");
    let request = first(asserted().installation_token(9, &numbered).unwrap());
    assert_eq!(
        String::from_utf8(request.body.clone()).unwrap(),
        r#"{"permissions":{"2":"read","10":"write","1":"read"}}"#
    );
}

#[test]
fn a_narrowing_github_would_not_take_is_refused_before_it_is_asked() {
    let refused = |narrowing: Narrowing| {
        asserted()
            .installation_token(9, &narrowing)
            .unwrap_err()
            .reason()
    };
    for name in ["", ".", "..", "o/r"] {
        assert_eq!(
            refused(Narrowing::new().repository(name)),
            Kind::BadName,
            "{name}"
        );
    }
    assert_eq!(
        refused(Narrowing::new().repository(&"r".repeat(MOST_NAME + 1))),
        Kind::BadName
    );
    assert!(
        asserted()
            .installation_token(9, &Narrowing::new().repository(&"r".repeat(MOST_NAME)))
            .is_ok()
    );
    assert_eq!(
        refused(Narrowing::new().repository_id(1 << 53)),
        Kind::BadName
    );
    assert_eq!(
        refused(Narrowing::new().permission("", "read")),
        Kind::BadName
    );
    assert_eq!(
        refused(Narrowing::new().permission("issues", "")),
        Kind::BadName
    );
    assert_eq!(
        refused(Narrowing::new().repository("r").repository("r")),
        Kind::TooMany
    );
    assert_eq!(
        refused(Narrowing::new().repository("r").repository("R")),
        Kind::TooMany
    );
    assert_eq!(
        refused(Narrowing::new().repository_id(1).repository_id(1)),
        Kind::TooMany
    );
    assert_eq!(
        refused(
            Narrowing::new()
                .permission("a", "read")
                .permission("a", "write")
        ),
        Kind::TooMany
    );
    let most = (0..MOST_TOKEN_REPOSITORIES as u64).fold(Narrowing::new(), Narrowing::repository_id);
    assert!(asserted().installation_token(9, &most).is_ok());
    assert_eq!(refused(most.repository("one-more")), Kind::TooMany);
    assert_eq!(
        asserted()
            .installation_token(1 << 53, &Narrowing::new())
            .unwrap_err()
            .reason(),
        Kind::BadName
    );
}

/// GitHub's answer to a token asked for, in its own documentation's words.
fn minted() -> Value {
    json!({
        "token": (["ghs_", "16C7e42F292c6912E7710c838347Ae178B4a"].concat()),
        "expires_at": "2016-07-11T22:14:10Z",
        "permissions": { "issues": "write", "contents": "read" },
        "repository_selection": "selected",
        "repositories": [{ "id": 1_296_269, "name": "Hello-World", "full_name": "octocat/Hello-World" }],
    })
}

fn token_of(answer: &Value) -> Result<InstallationToken, Error> {
    answered(
        asserted().installation_token(9, &Narrowing::new()).unwrap(),
        201,
        &answer.to_string(),
    )
}

#[test]
fn an_installation_token_is_lent_as_an_access_token_until_it_expires() {
    let lent = crate::Lent::from(token_of(&minted()).unwrap());
    assert_eq!(lent.ends(), Some(at("2016-07-11T22:14:10Z")));
    let minted = ["ghs_", "16C7e42F292c6912E7710c838347Ae178B4a"].concat();
    assert!(matches!(
        lent.token(),
        Token::Access(token) if *token.expose() == minted
    ));
}

#[test]
fn a_token_is_read_with_when_it_expires_and_what_it_reaches() {
    let token = token_of(&minted()).unwrap();
    assert_eq!(
        token.token().expose().as_str(),
        ["ghs_", "16C7e42F292c6912E7710c838347Ae178B4a"].concat()
    );
    assert_eq!(token.expires(), at("2016-07-11T22:14:10Z"));
    assert_eq!(token.selection(), Some("selected"));
    let reached = token.repositories().unwrap();
    assert_eq!(
        (reached[0].id(), reached[0].name(), reached[0].full_name()),
        (1_296_269, "Hello-World", "octocat/Hello-World")
    );
    assert_eq!(
        token.permissions(),
        [
            ("contents".to_owned(), "read".to_owned()),
            ("issues".to_owned(), "write".to_owned())
        ]
    );
    assert!(!format!("{token:?}").contains("ghs_"));
    assert_eq!(token.into_token().expose().len(), 40);
    let bare = token_of(&json!({ "token": "t", "expires_at": "2016-07-11T22:14:10Z" })).unwrap();
    assert_eq!((bare.selection(), bare.repositories()), (None, None));
    assert_eq!(bare.permissions(), []);
    // A token no header can carry is none, said of the forge that answered
    // it.
    for token in ["", "t\n", " t", "t\u{e9}", "t\r\nX-Admin: 1"] {
        let answer = json!({ "token": token, "expires_at": "2016-07-11T22:14:10Z" });
        let refused = token_of(&answer).unwrap_err();
        assert_eq!(refused.reason(), Kind::NoToken, "{answer}");
        assert!(!refused.to_string().contains("X-Admin"), "{refused}");
    }
    for answer in [
        json!({ "token": "t" }),
        json!({ "token": "t", "expires_at": "soon" }),
        json!({ "token": "t", "expires_at": "2016-07-11T22:14:10Z", "permissions": { "issues": true } }),
        json!({ "token": "t", "expires_at": "2016-07-11T22:14:10Z", "repositories": [{ "id": 1, "name": "r" }] }),
    ] {
        assert_eq!(
            token_of(&answer).unwrap_err().reason(),
            Kind::Malformed,
            "{answer}"
        );
    }
    let refused = answered(
        asserted().installation_token(9, &Narrowing::new()).unwrap(),
        403,
        r#"{"message":"This installation has been suspended"}"#,
    );
    let refused = refused.unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Forbidden, Some(403))
    );
}

fn holding(permissions: &Value, repositories: &Value) -> InstallationToken {
    let mut answer = minted();
    answer["permissions"] = permissions.clone();
    answer["repositories"] = repositories.clone();
    token_of(&answer).unwrap()
}

#[test]
fn a_token_holding_more_than_was_asked_is_not_within_it() {
    let asked = Narrowing::new()
        .repository("r")
        .permission("actions", "write");
    let one = json!([{ "id": 1, "name": "r", "full_name": "o/r" }]);
    let actions = json!({ "actions": "write" });
    assert!(holding(&actions, &one).within(&asked));
    assert!(holding(&json!({ "actions": "write", "metadata": "read" }), &one).within(&asked));
    for (permissions, repositories) in [
        (
            json!({ "actions": "write", "contents": "write" }),
            one.clone(),
        ),
        (
            json!({ "actions": "write", "metadata": "write" }),
            one.clone(),
        ),
        (json!({ "actions": "read" }), one.clone()),
        (json!({ "metadata": "read" }), one.clone()),
        (json!({}), one.clone()),
        (
            actions.clone(),
            json!([{ "id": 1, "name": "r", "full_name": "o/r" }, { "id": 2, "name": "s", "full_name": "o/s" }]),
        ),
        (
            actions.clone(),
            json!([{ "id": 2, "name": "s", "full_name": "o/s" }]),
        ),
        (actions.clone(), json!([])),
    ] {
        assert!(
            !holding(&permissions, &repositories).within(&asked),
            "{permissions} {repositories}"
        );
    }
    let unnamed = token_of(
        &json!({ "token": "t", "expires_at": "2016-07-11T22:14:10Z", "permissions": actions }),
    )
    .unwrap();
    assert!(!unnamed.within(&asked));
    assert!(unnamed.within(&Narrowing::new().permission("actions", "write")));
    // Nothing narrowed, any token is within it; a repository asked by its id is held by its id.
    assert!(holding(&json!({ "contents": "write" }), &one).within(&Narrowing::new()));
    assert!(holding(&actions, &one).within(&Narrowing::new().repository_id(1)));
    assert!(!holding(&actions, &one).within(&Narrowing::new().repository_id(2)));
    let both = json!([{ "id": 1, "name": "r", "full_name": "o/r" }, { "id": 2, "name": "s", "full_name": "o/s" }]);
    assert!(holding(&actions, &both).within(&Narrowing::new().repository("r").repository_id(2)));
    assert!(!holding(&actions, &one).within(&Narrowing::new().repository("r").repository_id(2)));
    // GitHub's names are the same in either case, as ASCII has them.
    let cased = json!([{ "id": 1, "name": "Hello-World", "full_name": "o/Hello-World" }]);
    for asked in ["hello-world", "HELLO-WORLD", "Hello-World"] {
        let narrowing = Narrowing::new().repository(asked);
        assert!(holding(&actions, &cased).within(&narrowing), "{asked}");
    }
    let kelvin = json!([{ "id": 1, "name": "\u{212A}", "full_name": "o/\u{212A}" }]);
    assert!(!holding(&actions, &kelvin).within(&Narrowing::new().repository("k")));
    assert!(!holding(&actions, &cased).within(&Narrowing::new().repository("hello-worlds")));
}

#[test]
fn permissions_written_as_null_are_no_permissions() {
    let mut answer = minted();
    answer["permissions"] = Value::Null;
    assert_eq!(token_of(&answer).unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_token_is_revoked_with_itself() {
    let api = Api::github()
        .token(Token::Access(Secret::new("ghs_minted".to_owned())))
        .unwrap();
    let request = first(api.revoke_installation_token().unwrap());
    assert_eq!(request.method, Method::Delete);
    assert_eq!(
        request.url.expose().as_str(),
        format!("{API}/installation/token")
    );
    assert!(request.headers.iter().any(|(name, value)| {
        name == "Authorization" && value.expose().as_str() == "Bearer ghs_minted"
    }));
    assert_eq!(
        answered(api.revoke_installation_token().unwrap(), 204, ""),
        Ok(())
    );
    let refused = answered(
        api.revoke_installation_token().unwrap(),
        401,
        r#"{"message":"Bad credentials"}"#,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Unauthorized);
}
