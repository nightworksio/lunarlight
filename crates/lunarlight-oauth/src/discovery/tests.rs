use lunarlight_http::Headers;

use super::*;

/// The example answer of `OpenID` Connect Discovery 1.0, section 4.2.
const OPENID: &str = r#"{
   "issuer":
     "https://server.example.com",
   "authorization_endpoint":
     "https://server.example.com/connect/authorize",
   "token_endpoint":
     "https://server.example.com/connect/token",
   "token_endpoint_auth_methods_supported":
     ["client_secret_basic", "private_key_jwt"],
   "token_endpoint_auth_signing_alg_values_supported":
     ["RS256", "ES256"],
   "userinfo_endpoint":
     "https://server.example.com/connect/userinfo",
   "check_session_iframe":
     "https://server.example.com/connect/check_session",
   "end_session_endpoint":
     "https://server.example.com/connect/end_session",
   "jwks_uri":
     "https://server.example.com/jwks.json",
   "registration_endpoint":
     "https://server.example.com/connect/register",
   "scopes_supported":
     ["openid", "profile", "email", "address",
      "phone", "offline_access"],
   "response_types_supported":
     ["code", "code id_token", "id_token", "id_token token"],
   "subject_types_supported":
     ["public", "pairwise"],
   "id_token_signing_alg_values_supported":
     ["RS256", "ES256", "HS256"],
   "claims_parameter_supported":
     true,
   "service_documentation":
     "http://server.example.com/connect/service_documentation.html"
  }"#;

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn read(body: &str) -> Result<Metadata, Error> {
    Metadata::read(&answer(200, body), "https://server.example.com")
}

#[test]
fn the_configuration_of_openid_connect_discovery_section_4_2() {
    let metadata = read(OPENID).unwrap();
    assert_eq!(metadata.issuer(), "https://server.example.com");
    assert_eq!(
        metadata.authorization_endpoint(),
        Some("https://server.example.com/connect/authorize")
    );
    assert_eq!(
        metadata.token_endpoint(),
        Some("https://server.example.com/connect/token")
    );
    assert_eq!(
        metadata.jwks_uri(),
        Some("https://server.example.com/jwks.json")
    );
    assert_eq!(
        metadata.endpoint("end_session_endpoint"),
        Some("https://server.example.com/connect/end_session")
    );
    assert_eq!(metadata.endpoint("check_session_iframe"), None);
    assert_eq!(metadata.endpoint("revocation_endpoint"), None);
    assert_eq!(
        metadata.supported("token_endpoint_auth_methods_supported"),
        Some(
            &[
                "client_secret_basic".to_owned(),
                "private_key_jwt".to_owned()
            ][..]
        )
    );
    assert_eq!(metadata.supported("grant_types_supported"), None);
    assert!(!metadata.pkce());
    assert!(!metadata.iss_parameter());
}

#[test]
fn a_service_that_lists_s256_takes_pkce_and_one_that_names_itself_says_so() {
    let metadata = read(
        r#"{"issuer":"https://server.example.com","code_challenge_methods_supported":["plain","S256"],"authorization_response_iss_parameter_supported":true}"#,
    )
    .unwrap();
    assert!(metadata.pkce());
    assert!(metadata.iss_parameter());
    let plain = read(
        r#"{"issuer":"https://server.example.com","code_challenge_methods_supported":["plain"],"authorization_response_iss_parameter_supported":false}"#,
    )
    .unwrap();
    assert!(!plain.pkce());
    assert!(!plain.iss_parameter());
}

#[test]
fn metadata_for_another_issuer_is_not_read() {
    for body in [
        r#"{"issuer":"https://server.example.com/"}"#,
        r#"{"issuer":"https://evil.example.com"}"#,
        r#"{"issuer":null}"#,
        "{}",
    ] {
        assert_eq!(read(body), Err(Error::new(Reason::Issuer)), "{body}");
    }
}

#[test]
fn metadata_of_the_wrong_shape_or_with_an_endpoint_no_credential_goes_to_is_refused() {
    for body in [
        r#"{"issuer":7}"#,
        r#"{"issuer":"https://server.example.com","token_endpoint":7}"#,
        r#"{"issuer":"https://server.example.com","scopes_supported":"openid"}"#,
        r#"{"issuer":"https://server.example.com","scopes_supported":["openid",7]}"#,
        r#"{"issuer":"https://server.example.com","authorization_response_iss_parameter_supported":"true"}"#,
        r#"{"issuer":"https://server.example.com","issuer":"https://server.example.com"}"#,
    ] {
        assert_eq!(read(body), Err(Error::new(Reason::Malformed)), "{body}");
    }
    for body in [
        r#"{"issuer":"https://server.example.com","token_endpoint":"http://server.example.com/token"}"#,
        r#"{"issuer":"https://server.example.com","jwks_uri":"https://server.example.com/jwks#a"}"#,
    ] {
        assert_eq!(read(body), Err(Error::new(Reason::Url)), "{body}");
    }
    assert_eq!(
        Metadata::read(&answer(404, "{}"), "https://server.example.com")
            .unwrap_err()
            .reason(),
        Reason::Refused
    );
}

#[test]
fn the_urls_of_openid_connect_discovery_section_4_1_and_rfc_8414_section_3_1() {
    let openid = WellKnown::OpenIdConfiguration;
    let oauth = WellKnown::OAuthAuthorizationServer;
    for (well_known, issuer, url) in [
        (
            openid,
            "https://example.com",
            "https://example.com/.well-known/openid-configuration",
        ),
        (
            openid,
            "https://example.com/",
            "https://example.com/.well-known/openid-configuration",
        ),
        (
            openid,
            "https://example.com/issuer1",
            "https://example.com/issuer1/.well-known/openid-configuration",
        ),
        (
            openid,
            "https://example.com/issuer1/",
            "https://example.com/issuer1/.well-known/openid-configuration",
        ),
        (
            oauth,
            "https://example.com",
            "https://example.com/.well-known/oauth-authorization-server",
        ),
        (
            oauth,
            "https://example.com/",
            "https://example.com/.well-known/oauth-authorization-server",
        ),
        (
            openid,
            "https://example.com/issuer1//",
            "https://example.com/issuer1/.well-known/openid-configuration",
        ),
        (
            openid,
            "https://example.com//",
            "https://example.com/.well-known/openid-configuration",
        ),
        (
            oauth,
            "https://example.com/issuer1",
            "https://example.com/.well-known/oauth-authorization-server/issuer1",
        ),
        (
            oauth,
            "https://example.com/issuer1///",
            "https://example.com/.well-known/oauth-authorization-server/issuer1",
        ),
        (
            oauth,
            "https://example.com//",
            "https://example.com/.well-known/oauth-authorization-server",
        ),
        (
            oauth,
            "http://localhost:8080/realms/a",
            "http://localhost:8080/.well-known/oauth-authorization-server/realms/a",
        ),
    ] {
        assert_eq!(well_known.url(issuer).as_deref(), Ok(url), "{issuer}");
    }
    for issuer in [
        "http://example.com",
        "https://example.com/?tenant=a",
        "https://example.com/#a",
    ] {
        assert_eq!(openid.url(issuer), Err(Error::new(Reason::Url)), "{issuer}");
    }
}

#[test]
fn metadata_is_asked_for_as_json() {
    let request = WellKnown::OpenIdConfiguration
        .request("https://example.com")
        .unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://example.com/.well-known/openid-configuration"
    );
    assert_eq!(
        request
            .headers
            .get("Accept")
            .map(|value| value.expose().as_str().to_owned())
            .as_deref(),
        Some("application/json")
    );
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(
        WellKnown::OpenIdConfiguration
            .request("ftp://example.com")
            .is_err()
    );
}

#[test]
fn plain_http_elsewhere_is_asked_and_read_only_where_it_is_allowed() {
    let issuer = "http://keycloak:8080/realms/test";
    assert_eq!(
        WellKnown::OpenIdConfiguration.request(issuer),
        Err(Error::new(Reason::Url))
    );
    let request = WellKnown::OAuthAuthorizationServer
        .request_allowing_http(issuer)
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "http://keycloak:8080/.well-known/oauth-authorization-server/realms/test"
    );
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(
        WellKnown::OpenIdConfiguration
            .request_allowing_http("ftp://keycloak")
            .is_err()
    );
    let body = format!(r#"{{"issuer":"{issuer}","token_endpoint":"{issuer}/token"}}"#);
    assert_eq!(
        Metadata::read(&answer(200, &body), issuer),
        Err(Error::new(Reason::Url))
    );
    let metadata = Metadata::read_allowing_http(&answer(200, &body), issuer).unwrap();
    assert_eq!(
        metadata.token_endpoint(),
        Some("http://keycloak:8080/realms/test/token")
    );
}
