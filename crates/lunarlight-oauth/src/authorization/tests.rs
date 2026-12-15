use lunarlight_http::base::Fault;

use super::*;

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn state() -> State {
    State::new(secret("xyz")).unwrap()
}

fn verifier() -> Verifier {
    Verifier::new(secret("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")).unwrap()
}

#[test]
fn the_request_of_rfc_6749_section_4_1_1_with_the_challenge_of_rfc_7636() {
    let url = Authorization::new("s6BhdRkqt3", &state(), &verifier())
        .redirect_uri("https://client.example.com/cb")
        .url("https://server.example.com/authorize")
        .unwrap();
    assert_eq!(
        url.expose(),
        "https://server.example.com/authorize?response_type=code&client_id=s6BhdRkqt3&state=xyz\
         &redirect_uri=https%3A%2F%2Fclient.example.com%2Fcb\
         &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256"
    );
    assert!(!format!("{url:?}").contains("xyz"));
}

#[test]
fn a_scope_and_parameters_of_its_own_follow_and_a_query_is_kept() {
    let url = Authorization::new("app", &state(), &verifier())
        .scope("openid email")
        .with("nonce", "n-0S6_WzA2Mj")
        .url("https://server.example.com/authorize?tenant=a")
        .unwrap();
    assert_eq!(
        url.expose(),
        "https://server.example.com/authorize?tenant=a&response_type=code&client_id=app&state=xyz\
         &scope=openid+email\
         &code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256\
         &nonce=n-0S6_WzA2Mj"
    );
}

#[test]
fn an_authorization_that_cannot_be_sent_is_refused() {
    let endpoint = "https://server.example.com/authorize";
    for authorization in [
        Authorization::new("", &state(), &verifier()),
        Authorization::new("app", &state(), &verifier())
            .redirect_uri("https://client.example.com/cb#a"),
        Authorization::new("app", &state(), &verifier()).scope(""),
        Authorization::new("app", &state(), &verifier())
            .scope("a")
            .scope("b"),
        Authorization::new("app", &state(), &verifier()).with("state", "other"),
        Authorization::new("app", &state(), &verifier()).with("code_challenge", "other"),
        Authorization::new("app", &state(), &verifier()).with("nonce", ""),
    ] {
        assert_eq!(
            authorization.url(endpoint).map(|_| ()),
            Err(Error::new(Reason::Setting)),
            "{authorization:?}"
        );
    }
    assert_eq!(
        Authorization::new("app", &state(), &verifier())
            .url("http://server.example.com/authorize")
            .map(|_| ()),
        Err(Error::url(Fault::Plain))
    );
}

#[test]
fn the_answer_of_rfc_6749_section_4_1_2_gives_its_code() {
    let code = callback(
        "https://client.example.com/cb?code=SplxlOBeZQQYbYS6WxSbIA&state=xyz",
        &state(),
        None,
    )
    .unwrap();
    assert_eq!(code.expose(), "SplxlOBeZQQYbYS6WxSbIA");
    assert_eq!(code.name(), Some("code"));
    let path = callback("/cb?state=xyz&code=a+b%2Fc#ignored", &state(), None).unwrap();
    assert_eq!(path.expose(), "a b/c");
}

#[test]
fn the_error_of_rfc_6749_section_4_1_2_1_is_a_refusal() {
    let error = callback(
        "https://client.example.com/cb?error=access_denied&state=xyz",
        &state(),
        None,
    )
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.code(), error.status()),
        (Reason::Refused, Some("access_denied"), None)
    );
    let shapeless = callback("/cb?error=Denied+By+You&state=xyz", &state(), None).unwrap_err();
    assert_eq!(
        (shapeless.reason(), shapeless.code()),
        (Reason::Refused, None)
    );
}

#[test]
fn an_answer_with_another_state_or_issuer_is_refused_before_it_is_read() {
    for url in [
        "/cb?code=a",
        "/cb?code=a&state=xy",
        "/cb?code=a&state=XYZ",
        "/cb?error=access_denied&state=other",
        "/cb",
        "code=a&state=xyz",
    ] {
        assert_eq!(
            callback(url, &state(), None),
            Err(Error::new(Reason::State)),
            "{url}"
        );
    }
    let issuer = Some("https://server.example.com");
    assert!(
        callback(
            "/cb?code=a&state=xyz&iss=https%3A%2F%2Fserver.example.com",
            &state(),
            issuer
        )
        .is_ok()
    );
    for url in [
        "/cb?code=a&state=xyz",
        "/cb?code=a&state=xyz&iss=https%3A%2F%2Fevil.example.com",
    ] {
        assert_eq!(
            callback(url, &state(), issuer),
            Err(Error::new(Reason::Issuer)),
            "{url}"
        );
    }
    assert!(callback("/cb?code=a&state=xyz&iss=anything", &state(), None).is_ok());
}

#[test]
fn an_answer_that_repeats_a_parameter_or_has_no_code_is_malformed() {
    for url in [
        "/cb?code=a&code=b&state=xyz",
        "/cb?state=xyz&state=xyz&code=a",
        "/cb?state=xyz",
        "/cb?state=xyz&code=",
    ] {
        assert_eq!(
            callback(url, &state(), None),
            Err(Error::new(Reason::Malformed)),
            "{url}"
        );
    }
}

#[test]
fn plain_http_elsewhere_is_sent_to_only_where_it_is_allowed() {
    let endpoint = "http://keycloak:8080/realms/test/auth";
    let authorization = Authorization::new("app", &state(), &verifier());
    assert_eq!(
        authorization.url(endpoint).map(|_| ()),
        Err(Error::url(Fault::Plain))
    );
    let url = authorization.allowing_http().url(endpoint).unwrap();
    assert!(
        url.expose()
            .starts_with("http://keycloak:8080/realms/test/auth?response_type=code&client_id=app"),
        "{}",
        url.expose()
    );
}
