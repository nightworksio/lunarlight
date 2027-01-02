use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::{StoppedClock, answered, sendable};
use serde_json::{Value, json};

use super::*;
use crate::openid::FEWEST_RSA_BITS;
use crate::verified::{ProofKind, Verified};

/// The bot the vectors' tokens are issued for.
const APP: &str = "b07f0000-1111-2222-3333-444455556666";

/// The input of the vector `name` of `vectors/webhook/bot-framework/`,
/// without its seams.
fn vector(name: &str) -> Value {
    let text = match name {
        "accepted" => include_str!("../../../../../vectors/webhook/bot-framework/accepted.json"),
        "in-us-government" => include_str!(
            "../../../../../vectors/webhook/bot-framework/accepted-in-us-government.json"
        ),
        _ => panic!("{name} is no vector read here"),
    };
    let read: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
    read["input"].clone()
}

/// The token a vector's delivery carries.
fn token(input: &Value) -> String {
    let written = input["headers"][0][1].as_str().unwrap();
    written.strip_prefix("Bearer ").unwrap().to_owned()
}

fn set(input: &Value) -> Vec<u8> {
    input["bot_framework"]["jwks"].to_string().into_bytes()
}

fn clock() -> StoppedClock {
    StoppedClock::at("2027-01-15T08:00:00Z".parse::<Timestamp>().unwrap())
}

fn verified(cloud: BotFramework, headers: &Headers, keys: &JwkSet) -> Result<IdToken, VerifyError> {
    let verifier = RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS);
    answered(cloud.verify(&verifier, headers, APP, keys, &clock())).unwrap()
}

#[test]
fn each_cloud_names_its_issuer_and_its_metadata() {
    assert_eq!(BotFramework::default(), BotFramework::Public);
    assert_eq!(
        BotFramework::ALL,
        [BotFramework::Public, BotFramework::UsGovernment]
    );
    for cloud in BotFramework::ALL {
        assert_eq!(BotFramework::named(cloud.name()), Some(cloud));
        assert!(cloud.issuer().starts_with("https://api.botframework."));
        assert!(
            cloud
                .metadata()
                .ends_with("/v1/.well-known/openidconfiguration")
        );
    }
    assert_eq!(BotFramework::Public.name(), "public");
    assert_eq!(BotFramework::UsGovernment.name(), "us_government");
    assert_eq!(BotFramework::named("Public"), None);
    assert_eq!(BotFramework::named("us_government_dod"), None);
    assert_eq!(
        BotFramework::nearest("us-government"),
        Some(BotFramework::UsGovernment)
    );
    assert_eq!(BotFramework::nearest("private"), None);
    assert_eq!(
        BotFramework::Public.issuer(),
        "https://api.botframework.com"
    );
    assert_eq!(
        BotFramework::UsGovernment.issuer(),
        "https://api.botframework.us"
    );
    assert_eq!(
        BotFramework::Public.metadata(),
        "https://login.botframework.com/v1/.well-known/openidconfiguration"
    );
    assert_eq!(
        BotFramework::UsGovernment.metadata(),
        "https://login.botframework.azure.us/v1/.well-known/openidconfiguration"
    );
}

#[test]
fn a_token_is_held_to_its_cloud_s_rules_for_the_bot() {
    let input = vector("accepted");
    let keys = BotFramework::endorsed(&set(&input), "msteams").unwrap();
    let verifier = RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS);
    let checked = |cloud: BotFramework, app: &str| {
        let rules = cloud.rules(app);
        answered(rules.check(&verifier, &token(&input), &keys, &clock())).unwrap()
    };
    let accepted = checked(BotFramework::Public, APP).unwrap();
    assert_eq!(accepted.issuer(), "https://api.botframework.com");
    assert_eq!(accepted.subject(), None);
    assert_eq!(SERVICE_URL, "serviceurl");
    assert_eq!(
        accepted.claim(SERVICE_URL).as_deref(),
        Some("https://smba.trafficmanager.net/emea/")
    );
    // A claim's name is compared as it is written.
    assert_eq!(accepted.claim("serviceUrl"), None);
    assert_eq!(Verified::from(&accepted).proof(), ProofKind::Presented);
    assert_eq!(
        checked(BotFramework::UsGovernment, APP).unwrap_err(),
        lunarlight_openid::TokenError::WrongIssuer
    );
    assert_eq!(
        checked(BotFramework::Public, "another-bot").unwrap_err(),
        lunarlight_openid::TokenError::WrongAudience
    );
    // Five minutes either way, and not a second more.
    let at = |seconds: i64| StoppedClock::at(Timestamp::from_second(seconds).unwrap());
    let rules = BotFramework::Public.rules(APP);
    let held = |clock: StoppedClock| {
        answered(rules.check(&verifier, &token(&input), &keys, &clock)).unwrap()
    };
    assert!(held(at(1_800_003_600 + 299)).is_ok());
    assert!(matches!(
        held(at(1_800_003_600 + 300)),
        Err(lunarlight_openid::TokenError::OutsideTolerance { .. })
    ));
    assert_eq!(BOT_FRAMEWORK_LEEWAY, Duration::from_secs(300));
}

#[test]
fn a_delivery_carries_its_token_as_its_one_bearer_token() {
    let input = vector("accepted");
    let keys = BotFramework::endorsed(&set(&input), "msteams").unwrap();
    let written = token(&input);
    let headers = Headers::received([("Authorization", format!("Bearer {written}"))]);
    let accepted = verified(BotFramework::Public, &headers, &keys).unwrap();
    assert!(
        Verified::from(&accepted)
            .id()
            .unwrap()
            .starts_with("openid:")
    );
    let gov = vector("in-us-government");
    let headers = Headers::received([("authorization", format!("bearer {}", token(&gov)))]);
    let gov_keys = BotFramework::endorsed(&set(&gov), "msteams").unwrap();
    assert!(verified(BotFramework::UsGovernment, &headers, &gov_keys).is_ok());
    for (headers, refused) in [
        (
            Headers::received([("Content-Type", "application/json")]),
            VerifyError::Missing {
                what: "authorization".to_owned(),
            },
        ),
        (
            Headers::received([
                ("Authorization", format!("Bearer {written}")),
                ("Authorization", format!("Bearer {written}")),
            ]),
            VerifyError::Repeated {
                what: "authorization".to_owned(),
            },
        ),
        (
            Headers::received([("Authorization", "Basic YWxhZGRpbjpvcGVuc2VzYW1l")]),
            VerifyError::Malformed {
                what: "authorization".to_owned(),
            },
        ),
        (
            Headers::received([("Authorization", "Bearer abc.def")]),
            VerifyError::Malformed {
                what: "id_token".to_owned(),
            },
        ),
    ] {
        assert_eq!(
            verified(BotFramework::Public, &headers, &keys).unwrap_err(),
            refused
        );
    }
}

#[test]
fn the_keys_kept_are_those_endorsed_for_the_channel() {
    let key = |id: &str, endorsements: Value| {
        let input = vector("accepted");
        let mut key = input["bot_framework"]["jwks"]["keys"][0].clone();
        key["kid"] = json!(id);
        key["endorsements"] = endorsements;
        key
    };
    let set = json!({ "keys": [
        key("teams", json!(["msteams", "skype"])),
        key("web", json!(["webchat"])),
        key("none", json!([])),
        key("text", json!("msteams")),
        key("cased", json!(["MSTeams"])),
        key("numbered", json!([1])),
    ] });
    let written = set.to_string();
    let kept = |channel: &str| {
        let kept = BotFramework::endorsed(written.as_bytes(), channel).unwrap();
        kept.iter()
            .filter_map(|key| key.id().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(kept("msteams"), ["teams"]);
    assert_eq!(kept("skype"), ["teams"]);
    assert_eq!(kept("webchat"), ["web"]);
    assert_eq!(kept("MSTeams"), ["cased"]);
    assert_eq!(kept("emulator"), Vec::<String>::new());
    // A key without endorsements vouches for no channel.
    let mut bare = key("bare", Value::Null);
    bare.as_object_mut().unwrap().remove("endorsements");
    let bare = json!({ "keys": [bare] }).to_string();
    assert!(
        BotFramework::endorsed(bare.as_bytes(), "msteams")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_keys_passed_over_are_named_once_and_never_beside_one_endorsed() {
    let key = |id: Value, endorsements: Value| {
        let input = vector("accepted");
        let mut key = input["bot_framework"]["jwks"]["keys"][0].clone();
        key["kid"] = id;
        key["endorsements"] = endorsements;
        key
    };
    let mut bare = key(json!("bare"), Value::Null);
    bare.as_object_mut().unwrap().remove("endorsements");
    let mut nameless = key(Value::Null, json!(["webchat"]));
    nameless.as_object_mut().unwrap().remove("kid");
    let set = json!({ "keys": [
        key(json!("teams"), json!(["msteams"])),
        key(json!("web"), json!(["webchat"])),
        key(json!("shared"), json!(["webchat"])),
        key(json!("shared"), json!(["msteams"])),
        key(json!("web"), json!(["skype"])),
        bare,
        nameless,
        key(json!(7), json!(["webchat"])),
        key(json!("cased"), json!(["MSTeams"])),
    ] })
    .to_string();
    let endorsement = BotFramework::endorsement(set.as_bytes(), "msteams").unwrap();
    let ids: Vec<&str> = endorsement
        .keys()
        .iter()
        .filter_map(|key| key.id())
        .collect();
    assert_eq!(ids, ["teams", "shared"]);
    assert_eq!(endorsement.passed_over(), ["web", "bare", "cased"]);
    assert!(endorsement.passes_over("web"));
    assert!(!endorsement.passes_over("teams"));
    assert!(!endorsement.passes_over("shared"));
    assert!(!endorsement.passes_over("unknown"));
    let kept = BotFramework::endorsed(set.as_bytes(), "msteams").unwrap();
    let held: Vec<&str> = kept.iter().filter_map(|key| key.id()).collect();
    assert_eq!(held, ids);
    assert_eq!(
        BotFramework::endorsement(b"[]", "msteams").unwrap_err(),
        VerifyError::UnusableKey
    );
}

#[test]
fn a_key_set_is_read_within_crypto_s_limits() {
    for refused in [
        b"[]".as_slice(),
        b"{}",
        b"{\"keys\":{}}",
        b"{\"keys\":[]",
        b"not json",
        // A set that names a key of an object twice says two things to two
        // readers.
        br#"{"keys":[],"keys":[]}"#,
        br#"{"keys":[{"kty":"RSA","endorsements":["webchat"],"endorsements":["msteams"]}]}"#,
    ] {
        assert_eq!(
            BotFramework::endorsed(refused, "msteams").unwrap_err(),
            VerifyError::UnusableKey
        );
    }
    let limits = Limits::new();
    // As long as the limits take, padded with the space JSON allows.
    let empty = br#"{"keys":[]}"#;
    let mut longest = empty.to_vec();
    longest.resize(limits.most_bytes(), b' ');
    assert!(BotFramework::endorsed(&longest, "msteams").is_ok());
    longest.push(b' ');
    assert_eq!(
        BotFramework::endorsed(&longest, "msteams").unwrap_err(),
        VerifyError::UnusableKey
    );
    // Every key counts towards the limits, endorsed or not.
    let keys = |count: usize| {
        let listed: Vec<Value> = (0..count).map(|_| json!({ "kty": "none" })).collect();
        json!({ "keys": listed }).to_string()
    };
    assert!(BotFramework::endorsed(keys(limits.most_keys()).as_bytes(), "msteams").is_ok());
    assert_eq!(
        BotFramework::endorsed(
            keys(limits.most_keys().saturating_add(1)).as_bytes(),
            "msteams"
        )
        .unwrap_err(),
        VerifyError::UnusableKey
    );
}

#[test]
fn a_check_is_a_future_that_can_be_sent() {
    let verifier = RustCrypto::verifying();
    let (headers, keys, clock) = (Headers::new(), JwkSet::default(), clock());
    let checked = answered(sendable(
        BotFramework::Public.verify(&verifier, &headers, APP, &keys, &clock),
    ));
    assert!(checked.unwrap().is_err(), "there is no token to check");
}

#[test]
fn a_bearer_token_is_read_of_one_authorization_alone() {
    let read = |values: &[&str]| {
        let headers = Headers::received(values.iter().map(|value| ("Authorization", *value)));
        bearer(&headers).map(|token| token.expose().clone())
    };
    assert_eq!(read(&["bearer a.b.c "]).unwrap(), "a.b.c");
    assert!(matches!(read(&[]), Err(VerifyError::Missing { .. })));
    assert!(matches!(
        read(&["Bearer a", "Bearer a"]),
        Err(VerifyError::Repeated { .. })
    ));
    assert!(matches!(
        read(&["Basic YTpi"]),
        Err(VerifyError::Malformed { .. })
    ));
}
