use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::Method;
use lunarlight_http::base::Fault;
use lunarlight_testkit::exchange::header;

use super::*;
use crate::{MOST_ANSWER_BYTES, Reason};

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn body(request: &Request) -> String {
    String::from_utf8_lossy(&request.body).into_owned()
}

/// RFC 6749's example client, with its secret.
fn rfc_client() -> Client {
    Client::basic("s6BhdRkqt3", secret("gX1fBat3bV"))
}

#[test]
fn a_token_request_is_a_sealed_form_accepting_json_alone() {
    let request = Grant::client_credentials()
        .request("https://server.example.com/token", &rfc_client())
        .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://server.example.com/token"
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        header(&request, "Accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(header(&request, "User-Agent"), None);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(request.sealed);
    assert!(!format!("{request:?}").contains("gX1fBat3bV"));
}

#[test]
fn the_client_credentials_grant_of_rfc_6749_section_4_4_2() {
    let request = Grant::client_credentials()
        .request("https://server.example.com/token", &rfc_client())
        .unwrap();
    assert_eq!(body(&request), "grant_type=client_credentials");
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW")
    );
}

#[test]
fn the_refresh_of_rfc_6749_section_6() {
    let token = ["tGzv3JOkF0", "XG5Qx2TlKWIA"].concat();
    let request = Grant::refresh(secret(&token))
        .request("https://server.example.com/token", &rfc_client())
        .unwrap();
    assert_eq!(
        body(&request),
        format!("grant_type=refresh_token&refresh_token={token}")
    );
}

#[test]
fn a_refresh_token_is_exchanged_as_its_client_with_its_secret_where_it_has_one() {
    let endpoint = "https://oauth2.example.com/token";
    let refresh = secret("refresh");
    let request = Grant::refresh(refresh.clone())
        .request(endpoint, &Client::post("client.apps", secret("secret")))
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=refresh_token&refresh_token=refresh&client_id=client.apps&client_secret=secret"
    );
    let public = Grant::refresh(refresh)
        .request(endpoint, &Client::public("client.apps"))
        .unwrap();
    assert_eq!(
        body(&public),
        "grant_type=refresh_token&refresh_token=refresh&client_id=client.apps"
    );
}

#[test]
fn an_app_signs_in_with_its_secret_for_a_resources_default_scope() {
    let request = Grant::client_credentials()
        .scope("https://graph.example.com/.default")
        .request(
            "https://login.example.com/contoso.example/oauth2/v2.0/token",
            &Client::post("app", secret("password")),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=client_credentials&scope=https%3A%2F%2Fgraph.example.com%2F.default&client_id=app&client_secret=password"
    );
    assert_eq!(header(&request, "Authorization"), None);
}

#[test]
fn a_federated_credential_presents_another_partys_jwt_as_the_clients_proof() {
    let request = Grant::client_credentials()
        .scope("https://storage.example.com/.default")
        .request(
            "https://login.example.com/tenant/oauth2/v2.0/token",
            &Client::assertion(
                Some("00000000-0000-0000-0000-000000000001"),
                secret("ci-jwt"),
            ),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=client_credentials&scope=https%3A%2F%2Fstorage.example.com%2F.default&client_id=00000000-0000-0000-0000-000000000001&client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer&client_assertion=ci-jwt"
    );
}

#[test]
fn a_ci_token_is_exchanged_at_a_security_token_service() {
    let exchange = Exchange::new(secret("ci-jwt"), token_type::JWT);
    let request = Grant::token_exchange(exchange)
        .audience("//iam.example.com/projects/123/providers/ci")
        .scope("https://www.example.com/auth/storage")
        .requested_token_type(token_type::ACCESS_TOKEN)
        .request("https://sts.example.com/v1/token", &Client::unnamed())
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange\
         &audience=%2F%2Fiam.example.com%2Fprojects%2F123%2Fproviders%2Fci\
         &scope=https%3A%2F%2Fwww.example.com%2Fauth%2Fstorage\
         &requested_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token\
         &subject_token=ci-jwt\
         &subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt"
    );
}

#[test]
fn the_token_exchange_of_rfc_8693_section_2_3() {
    let exchange = Exchange::new(
        secret("accVkjcJyb4BWCxGsndESCJQbdFMogUC5PbRDqceLTC"),
        token_type::ACCESS_TOKEN,
    );
    let request = Grant::token_exchange(exchange)
        .resource("https://backend.example.com/api")
        .request(
            "https://as.example.com/as/token.oauth2",
            &Client::basic("rs08", secret("long-secure-random-secret")),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange\
         &resource=https%3A%2F%2Fbackend.example.com%2Fapi\
         &subject_token=accVkjcJyb4BWCxGsndESCJQbdFMogUC5PbRDqceLTC\
         &subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token"
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Basic cnMwODpsb25nLXNlY3VyZS1yYW5kb20tc2VjcmV0")
    );
}

#[test]
fn an_exchange_may_name_an_actor_and_several_audiences() {
    let exchange =
        Exchange::new(secret("s"), token_type::ACCESS_TOKEN).actor(secret("a"), token_type::JWT);
    let request = Grant::token_exchange(exchange)
        .audience("one")
        .audience("two")
        .request("https://as.example.com/token", &Client::unnamed())
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange&audience=one&audience=two\
         &subject_token=s&subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Aaccess_token\
         &actor_token=a&actor_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt"
    );
}

#[test]
fn a_signed_assertion_is_presented_as_the_grant() {
    let request = Grant::jwt_bearer(secret("eyJ.e.s"))
        .request("https://oauth2.example.com/token", &Client::unnamed())
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=eyJ.e.s"
    );
}

#[test]
fn the_code_of_rfc_6749_section_4_1_3_with_the_verifier_of_rfc_7636() {
    let verifier = Verifier::new(secret("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")).unwrap();
    let request = Grant::authorization_code(
        secret("SplxlOBeZQQYbYS6WxSbIA"),
        Some("https://client.example.com/cb"),
        Some(&verifier),
    )
    .request("https://server.example.com/token", &rfc_client())
    .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=authorization_code&code=SplxlOBeZQQYbYS6WxSbIA\
         &redirect_uri=https%3A%2F%2Fclient.example.com%2Fcb\
         &code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
    let bare = Grant::authorization_code(secret("c"), None, None)
        .request("https://server.example.com/token", &Client::public("app"))
        .unwrap();
    assert_eq!(
        body(&bare),
        "grant_type=authorization_code&code=c&client_id=app"
    );
}

#[test]
fn the_device_code_of_rfc_8628_section_3_4() {
    let request = Grant::device_code(secret("GmRhmhcxhwAzkoEqiMEg_DnyEysNkuNhszIySk9eS"))
        .request(
            "https://server.example.com/token",
            &Client::public("1406020730"),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code\
         &device_code=GmRhmhcxhwAzkoEqiMEg_DnyEysNkuNhszIySk9eS&client_id=1406020730"
    );
    assert_eq!(DEVICE_CODE, "urn:ietf:params:oauth:grant-type:device_code");
    let empty = Grant::device_code(secret(""));
    assert_eq!(
        empty
            .request("https://server.example.com/token", &Client::public("app"))
            .unwrap_err()
            .reason(),
        Reason::Setting
    );
}

#[test]
fn another_grant_takes_its_own_parameters() {
    let request = Grant::extension("urn:ietf:params:oauth:grant-type:saml2-bearer")
        .with("realm", "example")
        .with_secret("assertion", secret("PHNhbWxwOl..."))
        .request("https://server.example.com/token", &Client::public("app"))
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Asaml2-bearer\
         &realm=example&assertion=PHNhbWxwOl...&client_id=app"
    );
}

#[test]
fn a_value_that_cannot_be_sent_is_refused_when_the_request_is_written() {
    let endpoint = "https://server.example.com/token";
    let client = Client::public("app");
    let refused = [
        Grant::refresh(secret("")),
        Grant::jwt_bearer(secret("")),
        Grant::extension(""),
        Grant::client_credentials().scope(""),
        Grant::client_credentials().scope("a").scope("b"),
        Grant::client_credentials().with("grant_type", "password"),
        Grant::client_credentials().with("client_id", "other"),
        Grant::client_credentials().with("", "x"),
        Grant::client_credentials().resource(""),
        Grant::client_credentials()
            .requested_token_type("")
            .scope("a"),
        Grant::token_exchange(Exchange::new(secret(""), token_type::JWT)),
        Grant::token_exchange(Exchange::new(secret("s"), "")),
        Grant::token_exchange(
            Exchange::new(secret("s"), token_type::JWT).actor(secret(""), token_type::JWT),
        ),
        Grant::token_exchange(
            Exchange::new(secret(""), token_type::JWT).actor(secret("a"), token_type::JWT),
        ),
        Grant::token_exchange(Exchange::new(secret("s"), token_type::JWT))
            .with("subject_token", "again"),
    ];
    for grant in refused {
        assert_eq!(
            grant.request(endpoint, &client).map(|_| ()),
            Err(Error::new(Reason::Setting)),
            "{grant:?}"
        );
    }
    assert_eq!(
        Grant::client_credentials()
            .request(endpoint, &Client::basic("", secret("s")))
            .map(|_| ()),
        Err(Error::new(Reason::Setting))
    );
}

#[test]
fn a_request_goes_to_no_endpoint_a_credential_may_not_be_sent_to() {
    for endpoint in [
        "http://server.example.com/token",
        "https://server.example.com/token#x",
        "https://user@server.example.com/token",
    ] {
        assert_eq!(
            Grant::client_credentials()
                .request(endpoint, &rfc_client())
                .map(|_| ())
                .map_err(|error| error.reason()),
            Err(Reason::Url),
            "{endpoint}"
        );
    }
    assert!(
        Grant::client_credentials()
            .request("http://localhost:8080/token?tenant=a", &rfc_client())
            .is_ok()
    );
}

#[test]
fn plain_http_elsewhere_is_written_for_only_where_it_is_allowed() {
    let endpoint = "http://keycloak:8080/realms/test/token";
    assert_eq!(
        Grant::client_credentials()
            .request(endpoint, &rfc_client())
            .map(|_| ()),
        Err(Error::url(Fault::Plain))
    );
    let request = Grant::client_credentials()
        .scope("read")
        .allowing_http()
        .request(endpoint, &rfc_client())
        .unwrap();
    assert_eq!(request.url.expose().as_str(), endpoint);
    assert_eq!(body(&request), "grant_type=client_credentials&scope=read");
}

#[test]
fn a_refresh_is_written_in_the_order_its_caller_names() {
    let order = ["grant_type", "client_id", "refresh_token", "client_secret"];
    let request = Grant::refresh(secret("refresh"))
        .order(&order)
        .request(
            "https://oauth2.example.com/token",
            &Client::post("client.apps", secret("secret")),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=refresh_token&client_id=client.apps&refresh_token=refresh&client_secret=secret"
    );
    // A name the body does not send is passed over: one order serves a
    // public client too.
    let public = Grant::refresh(secret("refresh"))
        .order(&order)
        .request(
            "https://oauth2.example.com/token",
            &Client::public("client.apps"),
        )
        .unwrap();
    assert_eq!(
        body(&public),
        "grant_type=refresh_token&client_id=client.apps&refresh_token=refresh"
    );
}

#[test]
fn what_an_order_does_not_name_follows_it_as_it_was_and_a_name_given_again_stays_together() {
    let request = Grant::token_exchange(Exchange::new(secret("jwt"), token_type::JWT))
        .audience("a")
        .scope("s")
        .audience("b")
        .order(&["subject_token", "audience"])
        .request("https://sts.example.com/token", &Client::unnamed())
        .unwrap();
    assert_eq!(
        body(&request),
        "subject_token=jwt&audience=a&audience=b&grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange&scope=s&subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt"
    );
}

#[test]
fn an_order_that_names_a_parameter_twice_is_refused() {
    let refused = Grant::client_credentials()
        .order(&["scope", "grant_type", "scope"])
        .request("https://server.example.com/token", &rfc_client());
    assert_eq!(refused.unwrap_err().reason(), Reason::Setting);
    // The first failure is the one answered.
    let first = Grant::client_credentials()
        .scope("")
        .order(&["a", "a"])
        .identified("");
    assert_eq!(
        first
            .request("https://server.example.com/token", &rfc_client())
            .unwrap_err()
            .reason(),
        Reason::Setting
    );
}

#[test]
fn a_body_is_written_with_rfc_3986_s_unreserved_characters_where_asked() {
    let grant = Grant::client_credentials()
        .scope("https://graph.example.com/.default a*b~c")
        .encoding(Encoding::Unreserved);
    let request = grant
        .request(
            "https://login.example.com/tenant/oauth2/v2.0/token",
            &Client::post("app id", secret("s~cr*t+")),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        "grant_type=client_credentials&scope=https%3A%2F%2Fgraph.example.com%2F.default%20a%2Ab~c&client_id=app%20id&client_secret=s~cr%2At%2B"
    );
    let basic = grant
        .request(
            "https://login.example.com/token",
            &Client::basic("a b", secret("c~d")),
        )
        .unwrap();
    assert_eq!(
        header(&basic, "Authorization"),
        Some(format!("Basic {}", STANDARD.encode("a%20b:c~d")))
    );
}

#[test]
fn a_caller_narrows_the_answer_s_bound_and_names_its_agent() {
    let request = Grant::client_credentials()
        .within(16_384)
        .within(70_000)
        .identified("app/1.0 (+https://app.example.com)")
        .request("https://server.example.com/token", &rfc_client())
        .unwrap();
    assert_eq!(request.most, Some(16_384));
    let names: Vec<&str> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        names,
        ["User-Agent", "Content-Type", "Accept", "Authorization"]
    );
    assert_eq!(
        header(&request, "User-Agent").as_deref(),
        Some("app/1.0 (+https://app.example.com)")
    );
    let wider = Grant::client_credentials()
        .within(usize::MAX)
        .request("https://server.example.com/token", &rfc_client())
        .unwrap();
    assert_eq!(wider.most, Some(MOST_ANSWER_BYTES));
}

#[test]
fn an_agent_that_cannot_be_sent_is_refused() {
    for agent in [
        "",
        "app\r\nX-Other: 1",
        "app\0",
        "app\u{7f}",
        "app ",
        " app",
        "app\t",
    ] {
        let refused = Grant::client_credentials()
            .identified(agent)
            .request("https://server.example.com/token", &rfc_client());
        assert_eq!(refused.unwrap_err().reason(), Reason::Setting, "{agent:?}");
    }
    // A tab inside is a field-value's, as http writes it.
    let tabbed = Grant::client_credentials()
        .identified("app/1.0\t(+https://app.example.com)")
        .request("https://server.example.com/token", &rfc_client());
    assert!(tabbed.is_ok());
}

/// `grant`'s request at `endpoint` as `client`, as the request writes it
/// with every credential set to empty, and its preview: the two are held
/// to each other header by header, and body byte for byte.
fn previewed(grant: &Grant, endpoint: &str, client: &Client) -> Preview {
    let preview = grant.preview(endpoint, client).unwrap();
    let emptied = grant.written(endpoint, client, Secrets::Emptied).unwrap();
    assert_eq!(preview.method(), emptied.method);
    assert_eq!(preview.url(), emptied.url.expose().as_str());
    assert_eq!(preview.headers().len(), emptied.headers.iter().count());
    for ((name, value), (written, held)) in preview.headers().iter().zip(&emptied.headers) {
        assert_eq!(name, written);
        assert_eq!(value, held.expose().as_str(), "{name}");
    }
    assert_eq!(preview.body().as_bytes(), emptied.body.as_slice());
    preview
}

#[test]
fn a_refreshing_request_is_previewed_with_its_token_and_secret_left_empty() {
    let endpoint = "https://oauth2.example.com/token";
    let grant = Grant::refresh(secret("the-refresh-token")).identified("agent/1");
    let posted = Client::post("client.apps", secret("the-secret"));
    let preview = previewed(&grant, endpoint, &posted);
    assert_eq!(
        preview.body(),
        "grant_type=refresh_token&refresh_token=&client_id=client.apps&client_secret="
    );
    let headers = [
        ("User-Agent", "agent/1"),
        ("Content-Type", "application/x-www-form-urlencoded"),
        ("Accept", "application/json"),
    ];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(preview.headers(), headers);
    assert_eq!(preview.method(), Method::Post);
    assert_eq!(preview.url(), endpoint);
    // The request with its credentials holds the same, but for them.
    let sent = grant.request(endpoint, &posted).unwrap();
    let held = body(&sent)
        .replace("=the-refresh-token", "=")
        .replace("=the-secret", "=");
    assert_eq!(preview.body(), held);
    let sent: Vec<(String, String)> = sent
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect();
    assert_eq!(preview.headers(), sent);
    // Sent in HTTP Basic, the secret is left empty beside the client's id.
    let basic = previewed(&grant, endpoint, &rfc_client());
    let password = format!("Basic {}", STANDARD.encode("s6BhdRkqt3:"));
    let last = basic.headers().last().cloned();
    assert_eq!(last, Some(("Authorization".to_owned(), password)));
    assert_eq!(basic.body(), "grant_type=refresh_token&refresh_token=");
}

#[test]
fn an_asserting_request_is_previewed_with_its_assertion_left_empty() {
    let endpoint = "https://oauth2.example.com/token";
    let signed = secret("eyJ.e.s");
    let grant = Grant::jwt_bearer(signed.clone());
    let preview = previewed(&grant, endpoint, &Client::unnamed());
    assert_eq!(
        preview.body(),
        "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion="
    );
    let sent = grant.request(endpoint, &Client::unnamed()).unwrap();
    assert_eq!(preview.body(), body(&sent).replace("=eyJ.e.s", "="));
    // A client's assertion, and a grant held with no credential yet, alike.
    let proof = Client::assertion(Some("app"), signed);
    let preview = previewed(&Grant::client_credentials(), endpoint, &proof);
    assert_eq!(
        preview.body(),
        "grant_type=client_credentials&client_id=app&client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer&client_assertion="
    );
    let unsigned = previewed(&Grant::jwt_bearer(secret("")), endpoint, &Client::unnamed());
    assert_eq!(unsigned, previewed(&grant, endpoint, &Client::unnamed()));
}

#[test]
fn every_credential_of_every_grant_is_left_empty_in_its_preview() {
    let endpoint = "https://server.example.com/token?x=1";
    let verifier = Verifier::new(secret(&"v".repeat(43))).unwrap();
    for (grant, written) in [
        (
            Grant::authorization_code(secret("c"), Some("https://app/cb"), Some(&verifier)),
            "grant_type=authorization_code&code=&redirect_uri=https%3A%2F%2Fapp%2Fcb&code_verifier=&client_id=app",
        ),
        (
            Grant::token_exchange(
                Exchange::new(secret("s"), token_type::JWT).actor(secret("a"), token_type::JWT),
            )
            .audience("x")
            .with_secret("extra", secret("e")),
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Atoken-exchange&audience=x&extra=\
             &subject_token=&subject_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt\
             &actor_token=&actor_token_type=urn%3Aietf%3Aparams%3Aoauth%3Atoken-type%3Ajwt&client_id=app",
        ),
        (
            Grant::refresh(secret("r"))
                .order(&["client_id", "refresh_token"])
                .encoding(Encoding::Unreserved)
                .scope("a b"),
            "client_id=app&refresh_token=&grant_type=refresh_token&scope=a%20b",
        ),
    ] {
        let preview = previewed(&grant, endpoint, &Client::public("app"));
        assert_eq!(preview.body(), written);
        assert_eq!(preview.url(), endpoint);
    }
}

#[test]
fn a_preview_is_refused_what_its_request_is_refused_but_an_empty_credential() {
    let endpoint = "https://server.example.com/token";
    let client = Client::public("app");
    let taken = [
        Grant::refresh(secret("")),
        Grant::jwt_bearer(secret("")),
        Grant::token_exchange(
            Exchange::new(secret(""), token_type::JWT).actor(secret(""), token_type::JWT),
        ),
        Grant::client_credentials().with_secret("extra", secret("")),
    ];
    for grant in taken {
        assert_eq!(
            grant.request(endpoint, &client).map(|_| ()),
            Err(Error::new(Reason::Setting)),
            "{grant:?}"
        );
        assert!(grant.preview(endpoint, &client).is_ok(), "{grant:?}");
    }
    for client in [
        Client::post("app", secret("")),
        Client::basic("app", secret("")),
        Client::assertion(None, secret("")),
    ] {
        let grant = Grant::client_credentials();
        assert!(grant.request(endpoint, &client).is_err(), "{client:?}");
        assert!(grant.preview(endpoint, &client).is_ok(), "{client:?}");
    }
    let refused = [
        Grant::extension(""),
        Grant::client_credentials().scope(""),
        Grant::client_credentials().with("client_id", "other"),
        Grant::token_exchange(Exchange::new(secret("s"), "")),
        Grant::client_credentials().order(&["a", "a"]),
        Grant::client_credentials().identified(""),
    ];
    for grant in refused {
        assert_eq!(
            grant.preview(endpoint, &client),
            Err(Error::new(Reason::Setting)),
            "{grant:?}"
        );
    }
    let basic = Client::basic("", secret("s"));
    let unnamed = Grant::client_credentials().preview(endpoint, &basic);
    assert_eq!(unnamed, Err(Error::new(Reason::Setting)));
    let plain = Grant::client_credentials().preview("http://server.example.com/token", &client);
    assert_eq!(plain.map(|_| ()), Err(Error::url(Fault::Plain)));
}

/// A client secret bound to `server.example.com` alone.
fn bound_secret() -> Secret<String> {
    let secret: Secret<String> = Secret::named("CLIENT_SECRET", "gX1fBat3bV");
    secret.only_to(["server.example.com"]).unwrap()
}

/// The name of the secret and the host a request is refused for.
fn misdirected(request: &Request) -> Option<(Option<String>, Option<String>)> {
    let refused = request.misdirected()?;
    let secret = refused.secret().map(str::to_owned);
    Some((secret, refused.host().map(str::to_owned)))
}

/// However the client proves itself, its secret holds the request to the
/// hosts it is bound to: a token endpoint a setting points elsewhere is
/// not sent the secret.
#[test]
fn a_bound_client_secret_holds_the_request_to_its_hosts() {
    let elsewhere = Some((
        Some("CLIENT_SECRET".to_owned()),
        Some("login.evil.example".to_owned()),
    ));
    for client in [
        Client::basic("s6BhdRkqt3", bound_secret()),
        Client::post("s6BhdRkqt3", bound_secret()),
    ] {
        let grant = Grant::client_credentials();
        let here = grant.request("https://server.example.com/token", &client);
        assert_eq!(misdirected(&here.unwrap()), None);
        let there = grant.request("https://login.evil.example/token", &client);
        let there = there.unwrap();
        assert_eq!(misdirected(&there), elsewhere);
        assert!(there.unsendable().is_some());
        let shown = format!("{there:?} {:?}", there.unsendable());
        assert!(!shown.contains("gX1fBat3bV"), "{shown}");
    }
}

/// The secret in the body is kept by name and hosts, once, and one that
/// is bound to nothing holds the request to nothing.
#[test]
fn a_form_s_bound_secrets_are_kept_beside_the_body() {
    let posted = Client::post("s6BhdRkqt3", bound_secret());
    let request = Grant::client_credentials()
        .request("https://server.example.com/token", &posted)
        .unwrap();
    let names: Vec<_> = request
        .carries
        .iter()
        .map(lunarlight_secret::Carried::name)
        .collect();
    assert_eq!(names, [Some("CLIENT_SECRET")]);
    let free = Client::post("s6BhdRkqt3", secret("gX1fBat3bV"));
    let request = Grant::client_credentials()
        .request("https://login.evil.example/token", &free)
        .unwrap();
    assert_eq!(request.carries, Vec::<lunarlight_secret::Carried>::new());
    assert_eq!(misdirected(&request), None);
    // In HTTP Basic the header holds it, and nothing is kept beside.
    let basic = Client::basic("s6BhdRkqt3", bound_secret());
    let request = Grant::client_credentials()
        .request("https://server.example.com/token", &basic)
        .unwrap();
    assert_eq!(request.carries, Vec::<lunarlight_secret::Carried>::new());
}
