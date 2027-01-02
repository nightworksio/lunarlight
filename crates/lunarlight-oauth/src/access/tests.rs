use lunarlight_crypto::Jwk;
use lunarlight_crypto::jws::{sign, signing_input};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Method, Response, UnansweredKind};
use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, answered, sendable};

use super::*;
use crate::discovery::Metadata;
use crate::error::Reason;

const ISSUER: &str = "https://id.example";
const OTHER: &str = "https://other.example";
const API: &str = "https://api.example";

/// RFC 8037's key of appendix A.1, which signs `EdDSA`.
const ED25519: &str = r#"{"kty":"OKP","crv":"Ed25519","d":"nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}"#;

/// RFC 7515's key of appendix A.1, which signs HS256.
const SHARED: &str = r#"{"kty":"oct","k":"AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow"}"#;

const HEADER: &str = r#"{"typ":"at+jwt","alg":"EdDSA","kid":"one"}"#;
const CLAIMS: &str = r#"{"iss":"https://id.example","aud":"https://api.example","sub":"u1","client_id":"app","jti":"id-1","iat":1000,"exp":2000,"scope":"read"}"#;

/// The keys of `issuer`, at its `/keys`.
fn keys(issuer: &str) -> ProviderKeys {
    let document = format!(r#"{{"issuer":"{issuer}","jwks_uri":"{issuer}/keys"}}"#);
    let response = Response::new(200, Headers::new(), document);
    ProviderKeys::new(&Metadata::read(&response, issuer).unwrap()).unwrap()
}

/// What an issuer publishes: the key that signs, named `one`.
fn published() -> Response {
    let key = r#"{"keys":[{"kty":"OKP","crv":"Ed25519","kid":"one","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}]}"#;
    Response::new(200, Headers::new(), key)
}

fn api() -> AccessTokens {
    AccessTokens::new(keys(ISSUER), API, &[Algorithm::Ed25519])
}

/// The token of `header` and `claims`, signed by `key` under `algorithm`.
fn signed(key: &str, algorithm: Algorithm, header: &str, claims: &str) -> String {
    let key = Jwk::read(key.as_bytes()).unwrap();
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let token = answered(sign(
        &signer,
        algorithm,
        key.signing().unwrap(),
        header.as_bytes(),
        claims.as_bytes(),
    ));
    token.unwrap().unwrap().expose().clone()
}

fn token(header: &str, claims: &str) -> String {
    signed(ED25519, Algorithm::Ed25519, header, claims)
}

/// What `api` makes of `token` at `second`, asking through `http`.
fn check(
    api: &AccessTokens,
    http: &ScriptedHttp,
    second: i64,
    token: &str,
) -> Result<AccessToken, AccessTokenError> {
    let clock = StoppedClock::at(Timestamp::from_second(second).unwrap());
    let verifier = RustCrypto::verifying();
    answered(sendable(api.check(http, &clock, &verifier, token))).unwrap()
}

/// Why `api` refuses `token`, with its issuer asked for nothing.
fn unasked(api: &AccessTokens, token: &str) -> AccessTokenError {
    let http = ScriptedHttp::default();
    let refused = check(api, &http, 1_500, token).unwrap_err();
    http.finish().unwrap();
    refused
}

#[test]
fn a_token_of_a_named_issuer_for_this_api_is_taken() {
    let api = api();
    let http =
        ScriptedHttp::default().answering(Method::Get, "https://id.example/keys", published());
    let says = check(&api, &http, 1_500, &token(HEADER, CLAIMS)).unwrap();
    assert_eq!(says.subject(), Some("u1"));
    assert_eq!(says.granted(&["read"]), Ok(()));
    // The set is kept for the next.
    assert!(check(&api, &http, 1_501, &token(HEADER, CLAIMS)).is_ok());
    http.finish().unwrap();
}

#[test]
fn an_id_token_never_passes_for_an_access_token() {
    let api = api();
    for header in [
        r#"{"typ":"JWT","alg":"EdDSA","kid":"one"}"#,
        r#"{"alg":"EdDSA","kid":"one"}"#,
        r#"{"typ":1,"alg":"EdDSA","kid":"one"}"#,
    ] {
        assert_eq!(
            unasked(&api, &token(header, CLAIMS)),
            AccessTokenError::Type
        );
    }
}

#[test]
fn an_algorithm_is_the_apis_to_choose_and_never_a_shared_secrets() {
    let signed_by_another = token(r#"{"typ":"at+jwt","alg":"ES256","kid":"one"}"#, CLAIMS);
    assert_eq!(
        unasked(&api(), &signed_by_another),
        AccessTokenError::Algorithm
    );
    let none = token(r#"{"typ":"at+jwt","alg":"none"}"#, CLAIMS);
    assert_eq!(unasked(&api(), &none), AccessTokenError::Algorithm);
    let shared = AccessTokens::new(keys(ISSUER), API, &[Algorithm::HmacSha256]);
    let header = r#"{"typ":"at+jwt","alg":"HS256","kid":"one"}"#;
    let made = signed(SHARED, Algorithm::HmacSha256, header, CLAIMS);
    assert_eq!(unasked(&shared, &made), AccessTokenError::Algorithm);
    let no_algorithm = AccessTokens::new(keys(ISSUER), API, &[]);
    assert_eq!(
        unasked(&no_algorithm, &token(HEADER, CLAIMS)),
        AccessTokenError::Algorithm
    );
}

#[test]
fn a_token_that_cannot_pass_has_no_key_asked_for() {
    let api = api();
    let claimed = |was: &str, is: &str| {
        assert!(CLAIMS.contains(was), "{was}");
        token(HEADER, &CLAIMS.replace(was, is))
    };
    for (made, refused) in [
        (
            claimed("id.example", "evil.example"),
            AccessTokenError::Issuer,
        ),
        (
            claimed("api.example", "id.example"),
            AccessTokenError::Audience,
        ),
        (claimed("2000", "1440"), AccessTokenError::Expired),
        (claimed("1000", "1561"), AccessTokenError::NotYet),
        (
            claimed(r#""scope":"read""#, r#""cnf":{"jkt":"a"}"#),
            AccessTokenError::Bound,
        ),
        (claimed(r#""jti":"id-1","#, ""), AccessTokenError::Malformed),
        (
            claimed(r#""sub":"u1""#, r#""sub":1"#),
            AccessTokenError::Malformed,
        ),
        (claimed(r#""jti""#, r#""sub""#), AccessTokenError::Malformed),
        (token(HEADER, "[]"), AccessTokenError::Malformed),
        (
            token(r#"{"typ":"at+jwt","alg":"EdDSA","crit":["b64"]}"#, CLAIMS),
            AccessTokenError::Malformed,
        ),
        ("a.b".to_owned(), AccessTokenError::Malformed),
        (
            format!("{}.", signing_input(HEADER.as_bytes(), CLAIMS.as_bytes())),
            AccessTokenError::Malformed,
        ),
    ] {
        assert_eq!(unasked(&api, &made), refused, "{refused:?}");
    }
}

#[test]
fn the_leeway_is_a_minute_unless_it_is_set() {
    let late = token(HEADER, &CLAIMS.replace("2000", "1441"));
    let answers =
        || ScriptedHttp::default().answering(Method::Get, "https://id.example/keys", published());
    let http = answers();
    assert!(check(&api(), &http, 1_500, &late).is_ok());
    http.finish().unwrap();
    assert_eq!(
        unasked(&api().leeway(Duration::from_secs(59)), &late),
        AccessTokenError::Expired
    );
}

#[test]
fn what_a_token_says_of_its_issuer_only_picks_among_those_named() {
    let both = api().with_issuer(keys(OTHER)).with_audience("notes");
    assert_eq!(both.issuers().collect::<Vec<_>>(), [ISSUER, OTHER]);
    // The keys are asked for at the issuer it names, and nowhere else.
    let http =
        ScriptedHttp::default().answering(Method::Get, "https://other.example/keys", published());
    let claims = CLAIMS
        .replace("id.example", "other.example")
        .replace(API, "notes");
    let says = check(&both, &http, 1_500, &token(HEADER, &claims)).unwrap();
    assert_eq!(says.issuer(), Some(OTHER));
    http.finish().unwrap();
}

#[test]
fn a_form_is_of_the_issuer_it_was_named_for_and_of_no_other() {
    let form = || TokenForm::plain("azp").told_by_audience();
    let header = r#"{"typ":"JWT","alg":"EdDSA","kid":"one"}"#;
    let claims = CLAIMS.replace("client_id", "azp");
    let foreign = claims.replace("id.example", "other.example");
    let api = api().with_form(keys(OTHER), form()).unwrap();
    assert_eq!(api.issuers().collect::<Vec<_>>(), [ISSUER, OTHER]);
    let http =
        ScriptedHttp::default().answering(Method::Get, "https://other.example/keys", published());
    let says = check(&api, &http, 1_500, &token(header, &foreign)).unwrap();
    assert_eq!(says.client_id(), Some("app"));
    http.finish().unwrap();
    // The first issuer writes as RFC 9068 has it, whatever the other does.
    assert_eq!(
        unasked(&api, &token(header, &claims)),
        AccessTokenError::Type
    );
    assert_eq!(
        unasked(&api, &token(HEADER, &claims)),
        AccessTokenError::Malformed
    );

    let first = AccessTokens::of_form(keys(ISSUER), form(), API, &[Algorithm::Ed25519]).unwrap();
    let http =
        ScriptedHttp::default().answering(Method::Get, "https://id.example/keys", published());
    assert!(check(&first, &http, 1_500, &token(header, &claims)).is_ok());
    http.finish().unwrap();
    // What a form changes is where a claim is, and nothing of the rest.
    let apart = AccessTokens::of_form(
        keys(ISSUER),
        form().never_for(API),
        API,
        &[Algorithm::Ed25519],
    );
    let good = token(header, &claims);
    assert_eq!(unasked(&apart.unwrap(), &good), AccessTokenError::Audience);
    for (was, is, refused) in [
        ("api.example", "x.example", AccessTokenError::Audience),
        ("2000", "1440", AccessTokenError::Expired),
        (
            r#""aud":"https://api.example""#,
            r#""aud":["app","https://api.example"]"#,
            AccessTokenError::Type,
        ),
        (r#""azp":"app","#, "", AccessTokenError::Type),
        (r#""sub":"u1","#, "", AccessTokenError::Malformed),
        (r#""scope":"read""#, r#""cnf":{}"#, AccessTokenError::Bound),
        (
            r#""scope":"read""#,
            r#""nonce":"n""#,
            AccessTokenError::Type,
        ),
    ] {
        assert!(claims.contains(was), "{was}");
        let made = token(header, &claims.replace(was, is));
        assert_eq!(unasked(&first, &made), refused, "{is}");
    }
}

#[test]
fn a_form_that_cannot_tell_an_id_token_apart_is_refused_with_its_issuer() {
    let plain = || TokenForm::plain("azp");
    let made = AccessTokens::of_form(keys(ISSUER), plain(), API, &[Algorithm::Ed25519]);
    assert_eq!(made.unwrap_err().reason(), Reason::Setting);
    let added = api().with_form(keys(OTHER), plain());
    assert_eq!(added.unwrap_err().reason(), Reason::Setting);
}

#[test]
fn a_signature_is_checked_by_the_key_the_issuer_publishes() {
    let good = token(HEADER, CLAIMS);
    let (_, signature) = good.rsplit_once('.').unwrap();
    let raised = CLAIMS.replace(r#""scope":"read""#, r#""scope":"admin""#);
    let forged = format!(
        "{}.{signature}",
        signing_input(HEADER.as_bytes(), raised.as_bytes())
    );
    let unknown = token(r#"{"typ":"at+jwt","alg":"EdDSA","kid":"two"}"#, CLAIMS);
    for (made, refused) in [
        (forged, AccessTokenError::Signature),
        (unknown, AccessTokenError::UnknownKey),
    ] {
        let http =
            ScriptedHttp::default().answering(Method::Get, "https://id.example/keys", published());
        assert_eq!(check(&api(), &http, 1_500, &made), Err(refused));
        http.finish().unwrap();
    }
}

#[test]
fn a_token_whose_issuer_does_not_answer_is_not_called_bad() {
    let http = ScriptedHttp::default().failing(
        Method::Get,
        "https://id.example/keys",
        UnansweredKind::TimedOut,
    );
    let refused = check(&api(), &http, 1_500, &token(HEADER, CLAIMS)).unwrap_err();
    assert_eq!(
        refused.unchecked().map(crate::Error::reason),
        Some(Reason::Unanswered)
    );
    http.finish().unwrap();
}
