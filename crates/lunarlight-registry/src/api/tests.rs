use lunarlight_testkit::exchange::header;

use super::*;
use crate::registry::{CRATES_IO_API, HUB_API, NPM_API, PACKAGIST_API, PYPI_API};

fn token() -> Secret<String> {
    Secret::named("REGISTRY_TOKEN", "hunter2")
}

fn reason<T>(read: Result<T, Error>) -> Option<Kind> {
    read.err().map(|error| error.reason())
}

#[test]
fn each_registry_is_reached_at_its_public_instance() {
    for (registry, base) in [
        (Registry::Npm, NPM_API),
        (Registry::CratesIo, CRATES_IO_API),
        (Registry::Packagist, PACKAGIST_API),
        (Registry::PyPi, PYPI_API),
        (Registry::DockerHub, HUB_API),
    ] {
        let api = Api::public(registry);
        assert_eq!(api.base(), base);
        assert_eq!(api.registry(), registry);
        assert!(api.is_public());
        assert_eq!(api.read_within(), &Limits::new());
    }
}

#[test]
fn a_base_is_where_a_credential_may_be_sent() {
    for (given, base) in [
        ("https://npm.example/", "https://npm.example"),
        (
            "https://Npm.Example:4873/npm/",
            "https://Npm.Example:4873/npm",
        ),
    ] {
        let api = Api::at(Registry::Npm, given).unwrap();
        assert_eq!(api.base(), base);
        assert!(!api.is_public());
    }
    assert!(
        Api::at(Registry::Npm, "https://registry.npmjs.org/")
            .unwrap()
            .is_public()
    );
    for refused in [
        "http://npm.example",
        "https://user@npm.example",
        "https://npm.example/?a",
        "https://npm.example/#a",
        "npm.example",
    ] {
        assert_eq!(
            reason(Api::at(Registry::Npm, refused)),
            Some(Kind::BadUrl),
            "{refused}"
        );
    }
    let plain = Api::at_allowing_http(Registry::PyPi, "http://localhost:8080/simple/").unwrap();
    assert_eq!(plain.base(), "http://localhost:8080/simple");
    assert_eq!(
        reason(Api::at_allowing_http(Registry::PyPi, "ftp://localhost")),
        Some(Kind::BadUrl)
    );
}

#[test]
fn a_vendor_s_listing_is_at_a_base_as_strict_as_the_api_s_own() {
    let at = |api: &Api, base: &str| {
        api.clone()
            .vendors_listed_at(base, VendorListing::Packagist)
            .map(|api| api.vendors().1.to_owned())
            .map_err(|error| error.reason())
    };
    let strict = Api::at(Registry::Packagist, "https://mirror.example").unwrap();
    let public = Api::public(Registry::Packagist);
    let trusting = Api::at_allowing_http(Registry::Packagist, "http://localhost:8080").unwrap();
    for api in [&strict, &public, &trusting] {
        assert_eq!(
            at(api, "https://lists.example/a/"),
            Ok("https://lists.example/a".to_owned())
        );
        assert_eq!(at(api, "https://ci:t@lists.example"), Err(Kind::BadUrl));
        assert_eq!(at(api, "https://lists.example/?a=1"), Err(Kind::BadUrl));
    }
    let plain = "http://lists.example";
    assert_eq!(at(&strict, plain), Err(Kind::BadUrl));
    assert_eq!(at(&public, plain), Err(Kind::BadUrl));
    assert_eq!(at(&trusting, plain), Ok(plain.to_owned()));
}

#[test]
fn each_registry_takes_a_credential_its_own_way_or_none() {
    for registry in [Registry::Npm, Registry::Packagist] {
        assert!(Api::public(registry).token(token()).is_ok());
        assert_eq!(
            reason(Api::public(registry).account("ci", token())),
            Some(Kind::Unsupported)
        );
    }
    for registry in [Registry::PyPi, Registry::DockerHub] {
        assert!(Api::public(registry).account("ci", token()).is_ok());
        assert_eq!(
            reason(Api::public(registry).token(token())),
            Some(Kind::Unsupported)
        );
        for username in ["", "a:b", "a\nb", "a\u{7f}b"] {
            assert_eq!(
                reason(Api::public(registry).account(username, token())),
                Some(Kind::BadName),
                "{username:?}"
            );
        }
        // HTTP Basic takes what is no ASCII control, C1 controls among it.
        for username in ["c\u{85}i", "ç i"] {
            assert!(
                Api::public(registry).account(username, token()).is_ok(),
                "{username:?}"
            );
        }
    }
    assert_eq!(
        reason(Api::public(Registry::CratesIo).token(token())),
        Some(Kind::Unsupported)
    );
    assert_eq!(
        reason(Api::public(Registry::CratesIo).account("ci", token())),
        Some(Kind::Unsupported)
    );
    let api = Api::public(Registry::Npm).token(token()).unwrap();
    assert!(!format!("{api:?}").contains("hunter2"));
    // A token HTTP Basic carries is refused when it is given where it
    // cannot carry it, and taken where it is sent another way.
    for uncarried in ["hunter\n2", "hunter2\u{7f}", "\thunter2"] {
        let given = || Secret::new(uncarried.to_owned());
        assert_eq!(
            reason(Api::public(Registry::Packagist).token(given())),
            Some(Kind::BadToken),
            "{uncarried:?}"
        );
        assert_eq!(
            reason(Api::public(Registry::PyPi).account("ci", given())),
            Some(Kind::BadToken),
            "{uncarried:?}"
        );
        assert_eq!(
            reason(Api::public(Registry::Npm).token(given())),
            Some(Kind::BadToken),
            "{uncarried:?}"
        );
        assert!(
            Api::public(Registry::DockerHub)
                .account("ci", given())
                .is_ok()
        );
    }
    // A bearer token is sent as it is written, so one with a space at an
    // end, beyond ASCII or empty is refused too, where HTTP Basic, which
    // sends it in base64, carries it.
    for unwritten in [" hunter2", "hunter2 ", "h\u{fc}nter2", ""] {
        let given = || Secret::new(unwritten.to_owned());
        assert_eq!(
            reason(Api::public(Registry::Npm).token(given())),
            Some(Kind::BadToken),
            "{unwritten:?}"
        );
        assert!(Api::public(Registry::Packagist).token(given()).is_ok());
    }
    // A username that cannot be carried is named before the token.
    assert_eq!(
        reason(Api::public(Registry::PyPi).account("a:b", Secret::new("t\n".to_owned()))),
        Some(Kind::BadName)
    );
}

#[test]
fn crates_io_is_asked_only_by_a_caller_that_says_who_it_is() {
    let anonymous = Api::public(Registry::CratesIo);
    assert_eq!(reason(anonymous.package("jiff")), Some(Kind::NoAgent));
    assert_eq!(reason(anonymous.namespace("user:a")), Some(Kind::NoAgent));
    let mirror = Api::at(Registry::CratesIo, "https://crates.example/api/v1").unwrap();
    assert_eq!(reason(mirror.package("jiff")), Some(Kind::NoAgent));
    let named = anonymous.identified("bot (help@bot.example)");
    assert!(named.package("jiff").is_ok());
    assert!(Api::public(Registry::Npm).package("left-pad").is_ok());
}

#[test]
fn each_request_carries_the_agent_and_the_credential_below_the_base_alone() {
    let npm = Api::public(Registry::Npm).token(token()).unwrap();
    let asked = npm.get(&format!("{NPM_API}/left-pad"), media::JSON, None);
    for (name, value) in [
        ("Accept", "application/json"),
        ("User-Agent", "lunarlight-registry"),
        ("Authorization", "Bearer hunter2"),
    ] {
        assert_eq!(header(&asked, name).as_deref(), Some(value), "{name}");
    }
    assert_eq!(asked.headers.iter().count(), 3);
    assert_eq!(asked.most, Some(crate::limits::MOST_PACKUMENT_BYTES));
    let elsewhere = npm.get("https://registry.npmjs.org.example/x", media::JSON, None);
    assert_eq!(header(&elsewhere, "Authorization"), None);

    let packagist = Api::public(Registry::Packagist)
        .token(token())
        .unwrap()
        .identified("bot/1");
    let asked = packagist.get(&format!("{PACKAGIST_API}/p2/a/b.json"), media::JSON, None);
    assert_eq!(header(&asked, "User-Agent").as_deref(), Some("bot/1"));
    assert_eq!(
        header(&asked, "Authorization").as_deref(),
        Some("Basic dG9rZW46aHVudGVyMg==")
    );
    assert_eq!(
        asked
            .headers
            .get("authorization")
            .map(SecretText::redacted)
            .as_deref(),
        Some("Basic [REDACTED:REGISTRY_TOKEN]")
    );

    let pypi = Api::public(Registry::PyPi)
        .account("ci", Secret::new("t0k"))
        .unwrap();
    let asked = pypi.get(&format!("{PYPI_API}/six/"), media::JSON, None);
    assert_eq!(
        header(&asked, "Authorization").as_deref(),
        Some("Basic Y2k6dDBr")
    );
    assert_eq!(
        asked
            .headers
            .get("authorization")
            .map(SecretText::redacted)
            .as_deref(),
        Some("Basic [REDACTED]")
    );

    let hub = Api::public(Registry::DockerHub)
        .account("ci", token())
        .unwrap();
    let url = format!("{HUB_API}/namespaces/a/repositories/b/tags");
    assert_eq!(
        header(&hub.get(&url, media::JSON, None), "Authorization"),
        None
    );
    let exchanged = Credential::new(Secret::new("jwt-1".to_owned())).unwrap();
    assert_eq!(
        header(
            &hub.get(&url, media::JSON, Some(&exchanged)),
            "Authorization"
        )
        .as_deref(),
        Some("Bearer jwt-1")
    );
    // Below the base to RFC 3986, and sent to `evil.example` by a client.
    let hostile = "https://evil.example\\@hub.docker.com/v2/namespaces/a/repositories/b/tags";
    assert_eq!(
        header(
            &hub.get(hostile, media::JSON, Some(&exchanged)),
            "Authorization"
        ),
        None
    );
    let anonymous = Api::public(Registry::CratesIo).identified("bot");
    let unsigned = anonymous.get(&format!("{CRATES_IO_API}/crates"), media::JSON, None);
    assert_eq!(unsigned.headers.iter().count(), 2);
}

#[test]
fn a_docker_hub_account_is_exchanged_in_a_sealed_body() {
    let hub = Api::public(Registry::DockerHub)
        .account("ci", Secret::named("HUB_TOKEN", "dckr_pat_1"))
        .unwrap();
    let exchange = hub.exchange().unwrap();
    assert!(exchange.sealed);
    assert_eq!(exchange.method, Method::Post);
    assert_eq!(
        exchange.url.expose().as_str(),
        "https://hub.docker.com/v2/auth/token"
    );
    assert_eq!(exchange.most, Some(MOST_TOKEN_BYTES));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&exchange.body).unwrap(),
        serde_json::json!({ "identifier": "ci", "secret": "dckr_pat_1" })
    );
    assert_eq!(
        header(&exchange, "Content-Type").as_deref(),
        Some(media::JSON)
    );
    assert!(!format!("{exchange:?}").contains("dckr_pat_1"));
    assert!(!exchange.with_body().to_string().contains("dckr_pat_1"));
    let answer = lunarlight_testkit::exchange::response(200, &[], r#"{"access_token":"jwt-1"}"#);
    let held = hub.exchanged(&answer).unwrap();
    assert_eq!(
        (held.secret().name(), held.secret().expose().as_str()),
        (Some("HUB_TOKEN"), "jwt-1")
    );
    let unnamed = Api::public(Registry::DockerHub)
        .account("ci", Secret::new("dckr_pat_1"))
        .unwrap();
    assert_eq!(unnamed.exchanged(&answer).unwrap().secret().name(), None);
    let refused = lunarlight_testkit::exchange::response(401, &[], r#"{"message":"unauthorized"}"#);
    assert_eq!(
        hub.exchanged(&refused).unwrap_err().reason(),
        Kind::Unauthorized
    );
    assert!(Api::public(Registry::DockerHub).exchange().is_none());
    let bound = Secret::named("HUB_TOKEN", "dckr_\"pat\\2")
        .only_to(["registry.example"])
        .unwrap();
    let elsewhere = Api::public(Registry::DockerHub)
        .account("c\"i", bound)
        .unwrap()
        .exchange()
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&elsewhere.body).unwrap(),
        serde_json::json!({ "identifier": "c\"i", "secret": "dckr_\"pat\\2" })
    );
    let misdirected = elsewhere.misdirected().unwrap();
    assert_eq!(misdirected.secret(), Some("HUB_TOKEN"));
    assert_eq!(misdirected.host(), Some("hub.docker.com"));
    let pypi = Api::public(Registry::PyPi).account("ci", token()).unwrap();
    assert!(pypi.exchange().is_none());
    assert_eq!(
        Api::public(Registry::Npm)
            .exchanged(&answer)
            .unwrap()
            .secret()
            .name(),
        None
    );
}
