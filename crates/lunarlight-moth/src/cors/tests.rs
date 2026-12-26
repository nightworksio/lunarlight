use http::Request;
use http::header::{AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};

use super::*;

/// The head of a request of `method` with `headers`.
fn head(method: Method, headers: &[(&str, &str)]) -> Parts {
    let mut request = Request::builder().method(method).uri("/notes");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(()).unwrap().into_parts().0
}

/// `headers` as `(name, value)` pairs of text, in their order.
fn pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
        .collect()
}

/// A policy that lets `https://app.example` in to put and delete, sending
/// a JSON body and a token, and read `retry-after`.
fn listed() -> Cors {
    Cors::origins(["https://App.Example:443/"])
        .unwrap()
        .methods([Method::PUT, Method::DELETE, Method::PUT])
        .headers([CONTENT_TYPE, AUTHORIZATION])
        .exposed([RETRY_AFTER])
}

#[test]
fn an_origin_let_in_is_an_origin_alone() {
    for origin in [
        "https://app.example",
        "https://app.example/",
        "http://localhost:3000",
        "https://APP.example:443",
    ] {
        assert!(Cors::origins([origin]).is_ok(), "{origin}");
    }
    for origin in [
        "https://app.example/settings",
        "https://app.example?x=1",
        "https://user@app.example",
        "app.example",
        "ftp://app.example",
        "HTTPS://app.example",
        "null",
        "*",
    ] {
        assert_eq!(Cors::origins([origin]), Err(CorsError::Origin), "{origin}");
    }
    assert_eq!(CorsError::Origin.kind(), "origin");
    assert_eq!(CorsError::Credentials.kind(), "credentials");
    assert_eq!(
        CorsError::Origin.to_string(),
        "an origin let in is not an http or https URL of a host with nothing after it"
    );
    assert_eq!(
        CorsError::Credentials.to_string(),
        "credentials are let in from every origin"
    );
}

#[test]
fn credentials_are_let_in_from_listed_origins_alone() {
    assert_eq!(Cors::any().credentials(), Err(CorsError::Credentials));
    assert!(listed().credentials().is_ok());
}

#[test]
fn a_preflight_that_asks_for_what_is_let_in_is_answered_with_it() {
    let cors = listed()
        .credentials()
        .unwrap()
        .max_age(Duration::from_millis(600_900));
    let crossing = cors.crossing(&head(
        Method::OPTIONS,
        &[
            ("origin", "https://app.example"),
            ("access-control-request-method", "PUT"),
            (
                "access-control-request-headers",
                "Content-Type, authorization",
            ),
        ],
    ));
    let answer = crossing.preflight.unwrap().unwrap();
    assert_eq!(
        pairs(&answer),
        [
            ("access-control-allow-origin", "https://app.example"),
            ("access-control-allow-credentials", "true"),
            ("access-control-allow-methods", "PUT, DELETE"),
            (
                "access-control-allow-headers",
                "content-type, authorization"
            ),
            ("access-control-max-age", "600"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
    assert_eq!(
        pairs(&crossing.carried),
        [(
            "vary".to_owned(),
            "origin, access-control-request-method, access-control-request-headers".to_owned()
        )]
    );
}

#[test]
fn a_preflight_of_a_method_a_form_sends_asks_for_no_method_to_be_listed() {
    let cors = Cors::any();
    let answer = cors
        .crossing(&head(
            Method::OPTIONS,
            &[
                ("origin", "https://anyone.example"),
                ("access-control-request-method", "POST"),
            ],
        ))
        .preflight
        .unwrap()
        .unwrap();
    assert_eq!(
        pairs(&answer),
        [("access-control-allow-origin".to_owned(), "*".to_owned())]
    );
}

#[test]
fn a_preflight_is_refused_for_what_it_asks_that_is_not_let_in() {
    let cors = listed();
    let refused = |headers: &[(&str, &str)]| {
        cors.crossing(&head(Method::OPTIONS, headers))
            .preflight
            .unwrap()
            .unwrap_err()
    };
    let origin = ("origin", "https://app.example");
    let put = ("access-control-request-method", "PUT");
    assert_eq!(
        refused(&[("origin", "https://evil.example"), put]),
        CorsRefused::Origin
    );
    assert_eq!(refused(&[("origin", "null"), put]), CorsRefused::Origin);
    assert_eq!(
        refused(&[("origin", "https://app.example/x"), put]),
        CorsRefused::Origin
    );
    assert_eq!(
        refused(&[origin, ("origin", "https://app.example"), put]),
        CorsRefused::Origin
    );
    assert_eq!(
        refused(&[origin, ("access-control-request-method", "PATCH")]),
        CorsRefused::Method
    );
    assert_eq!(
        refused(&[origin, ("access-control-request-method", "PUT, GET")]),
        CorsRefused::Method
    );
    assert_eq!(refused(&[origin, put, put]), CorsRefused::Method);
    assert_eq!(
        refused(&[
            origin,
            put,
            ("access-control-request-headers", "content-type, x-secret")
        ]),
        CorsRefused::Headers
    );
    assert_eq!(
        refused(&[
            origin,
            put,
            ("access-control-request-headers", "content type")
        ]),
        CorsRefused::Headers
    );
    for (refusal, kind) in [
        (CorsRefused::Origin, "origin"),
        (CorsRefused::Method, "method"),
        (CorsRefused::Headers, "headers"),
    ] {
        assert_eq!(refusal.kind(), kind);
    }
}

#[test]
fn an_options_that_asks_for_no_method_or_names_no_origin_is_no_preflight() {
    let cors = listed();
    for headers in [
        &[("origin", "https://app.example")][..],
        &[("access-control-request-method", "PUT")][..],
    ] {
        assert!(
            cors.crossing(&head(Method::OPTIONS, headers))
                .preflight
                .is_none()
        );
    }
    let get = head(
        Method::GET,
        &[
            ("origin", "https://app.example"),
            ("access-control-request-method", "PUT"),
        ],
    );
    assert!(cors.crossing(&get).preflight.is_none());
}

#[test]
fn an_answer_to_a_page_let_in_says_it_may_read_it_and_every_answer_varies_by_origin() {
    let cors = listed().credentials().unwrap();
    let carried =
        |headers: &[(&str, &str)]| pairs(&cors.crossing(&head(Method::GET, headers)).carried);
    let own = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    };
    assert_eq!(
        carried(&[("origin", "https://app.example")]),
        own(&[
            ("vary", "origin"),
            ("access-control-allow-origin", "https://app.example"),
            ("access-control-allow-credentials", "true"),
            ("access-control-expose-headers", "retry-after"),
        ])
    );
    assert_eq!(
        carried(&[("origin", "https://evil.example")]),
        own(&[("vary", "origin")])
    );
    assert_eq!(carried(&[]), own(&[("vary", "origin")]));
    let any = Cors::any().crossing(&head(Method::GET, &[("origin", "null")]));
    assert_eq!(
        pairs(&any.carried),
        own(&[("access-control-allow-origin", "*")])
    );
    assert!(
        Cors::any()
            .crossing(&head(Method::GET, &[]))
            .carried
            .is_empty()
    );
}

#[test]
fn what_an_answer_carries_takes_the_place_of_a_handlers_and_varies_beside_its_own() {
    let crossing = listed().crossing(&head(Method::GET, &[("origin", "https://app.example")]));
    let mut answer = HeaderMap::new();
    answer.insert(VARY, HeaderValue::from_static("accept-encoding"));
    answer.insert(ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    crossing.carry(&mut answer);
    let varies: Vec<&str> = answer
        .get_all(VARY)
        .iter()
        .map(|value| value.to_str().unwrap())
        .collect();
    assert_eq!(varies, ["accept-encoding, origin"]);
    assert_eq!(
        answer.get_all(ACCESS_CONTROL_ALLOW_ORIGIN).iter().count(),
        1
    );
    assert_eq!(answer[ACCESS_CONTROL_ALLOW_ORIGIN], "https://app.example");
}

#[test]
fn an_answer_that_varies_by_what_cannot_be_read_varies_by_everything() {
    let crossing = listed().crossing(&head(Method::GET, &[]));
    let mut answer = HeaderMap::new();
    answer.insert(VARY, HeaderValue::from_bytes(b"caf\xe9").unwrap());
    crossing.carry(&mut answer);
    assert_eq!(answer[VARY], "*");
}

#[test]
fn a_listed_origin_is_let_past_where_it_is_sent_once_as_a_browser_writes_it() {
    let cors = listed();
    let past = |values: &[&str]| {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(ORIGIN, HeaderValue::from_str(value).unwrap());
        }
        cors.lets_past(&headers)
    };
    assert!(past(&["https://app.example"]));
    assert!(past(&["https://APP.example"]));
    assert!(!past(&["https://app.example:443"]));
    assert!(!past(&["https://app.example/"]));
    assert!(!past(&["http://app.example"]));
    assert!(!past(&[]));
    assert!(!past(&["https://app.example", "https://app.example"]));
}

#[test]
fn every_origin_is_let_past_but_with_a_credential_its_browser_added() {
    let past = |sent: &[(&str, &[u8])]| {
        let mut headers = HeaderMap::new();
        headers.insert(ORIGIN, HeaderValue::from_static("https://anyone.example"));
        for (name, value) in sent {
            headers.append(
                HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_bytes(value).unwrap(),
            );
        }
        Cors::any().lets_past(&headers)
    };
    assert!(past(&[]));
    assert!(past(&[("authorization", b"Bearer abc")]));
    assert!(past(&[("authorization", b"DPoP abc")]));
    assert!(past(&[("x-api-key", b"abc")]));
    assert!(!past(&[("cookie", b"session=abc")]));
    assert!(!past(&[("authorization", b"Basic YTpi")]));
    assert!(!past(&[("authorization", b"  digest username=\"a\"")]));
    assert!(!past(&[("authorization", b"Negotiate abc")]));
    assert!(!past(&[("authorization", b"NTLM abc")]));
    assert!(!past(&[
        ("authorization", b"Bearer abc"),
        ("authorization", b"Basic YTpi")
    ]));
    assert!(!past(&[("authorization", b"\xffabc")]));
}
