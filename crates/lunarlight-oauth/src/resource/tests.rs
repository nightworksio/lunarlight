use lunarlight_http::Headers;
use lunarlight_http::base::Fault;

use super::*;

const API: &str = "https://api.example/notes";

fn answer(body: &str) -> Response {
    Response::new(200, Headers::new(), body)
}

fn read(body: &str) -> Result<ProtectedResource, Error> {
    ProtectedResource::read(&answer(body), API)
}

#[test]
fn metadata_is_between_the_host_and_what_follows_it() {
    for (resource, url) in [
        (
            "https://a.example",
            "https://a.example/.well-known/oauth-protected-resource",
        ),
        (
            "https://a.example/",
            "https://a.example/.well-known/oauth-protected-resource",
        ),
        (
            "https://a.example/b/",
            "https://a.example/.well-known/oauth-protected-resource/b/",
        ),
        (
            "https://a.example:8443/?b=c",
            "https://a.example:8443/.well-known/oauth-protected-resource?b=c",
        ),
        (
            "https://a.example?b=/c",
            "https://a.example/.well-known/oauth-protected-resource?b=/c",
        ),
    ] {
        let api = ProtectedResource::new(resource).unwrap();
        assert_eq!(api.metadata_url(), url);
        let request = ProtectedResource::request(resource).unwrap();
        assert_eq!(request.url.expose().as_str(), url);
        assert_eq!(request.most, Some(crate::MOST_ANSWER_BYTES));
    }
}

#[test]
fn a_document_says_what_it_was_given_and_leaves_out_the_rest() {
    let bare = ProtectedResource::new(API).unwrap();
    assert_eq!(
        bare.document().unwrap(),
        r#"{"resource":"https://api.example/notes"}"#
    );
    let whole = bare
        .authorization_server("https://id.example")
        .authorization_server("https://login.example/a")
        .scope("read")
        .bearer_method("header")
        .bearer_method("body")
        .named("Notes \"é\"");
    assert_eq!(
        whole.document().unwrap(),
        concat!(
            r#"{"resource":"https://api.example/notes","#,
            r#""authorization_servers":["https://id.example","https://login.example/a"],"#,
            r#""scopes_supported":["read"],"bearer_methods_supported":["header","body"],"#,
            r#""resource_name":"Notes \"é\""}"#
        )
    );
    let back = read(&whole.document().unwrap()).unwrap();
    assert_eq!(back.resource(), API);
    assert_eq!(
        back.authorization_servers(),
        ["https://id.example", "https://login.example/a"]
    );
    assert_eq!(back.scopes(), ["read"]);
    assert_eq!(
        back.bearer_methods(),
        Some(&["header".to_owned(), "body".to_owned()][..])
    );
    assert_eq!(back.name(), Some("Notes \"é\""));
}

#[test]
fn a_document_that_says_little_is_read_as_that() {
    let bare = read(r#"{"resource":"https://api.example/notes","other":1}"#).unwrap();
    assert_eq!(bare.authorization_servers(), [] as [String; 0]);
    assert_eq!(bare.scopes(), [] as [String; 0]);
    assert_eq!((bare.bearer_methods(), bare.name()), (None, None));
    let none =
        read(r#"{"resource":"https://api.example/notes","bearer_methods_supported":[]}"#).unwrap();
    assert_eq!(none.bearer_methods(), Some(&[][..]));
}

#[test]
fn a_document_of_another_api_is_not_read() {
    for body in [
        r#"{"resource":"https://api.example/notes/"}"#,
        r#"{"resource":"https://api.example"}"#,
        r#"{"resource":null}"#,
        "{}",
    ] {
        let refused = read(body).unwrap_err();
        assert_eq!(refused.reason(), Reason::Resource, "{body}");
    }
}

#[test]
fn a_document_of_the_wrong_shape_is_refused() {
    let with = |member: &str| format!(r#"{{"resource":"https://api.example/notes",{member}}}"#);
    for member in [
        r#""resource":"https://api.example/notes""#,
        r#""authorization_servers":"https://id.example""#,
        r#""authorization_servers":[1]"#,
        r#""scopes_supported":{}"#,
        r#""bearer_methods_supported":"header""#,
        r#""resource_name":1"#,
    ] {
        let refused = read(&with(member)).unwrap_err();
        assert_eq!(refused.reason(), Reason::Malformed, "{member}");
    }
    let plain = read(&with(r#""authorization_servers":["http://id.example"]"#)).unwrap_err();
    assert_eq!(plain, Error::url(Fault::Plain).at_endpoint(SERVERS));
    let queried = read(&with(
        r#""authorization_servers":["https://a","https://b?c"]"#,
    ));
    assert_eq!(
        queried.unwrap_err(),
        Error::url(Fault::Query).at_endpoint(SERVERS)
    );
    let busy = ProtectedResource::read(&Response::new(503, Headers::new(), "{}"), API);
    assert_eq!(busy.unwrap_err().reason(), Reason::Busy);
}

#[test]
fn an_identifier_is_https_without_a_fragment_unless_http_is_allowed() {
    for (resource, fault) in [
        ("http://api.example", Fault::Plain),
        ("https://api.example/#a", Fault::Fragment),
        ("https://a:b@api.example", Fault::Login),
    ] {
        assert_eq!(
            ProtectedResource::new(resource).unwrap_err(),
            Error::url(fault)
        );
        assert_eq!(
            ProtectedResource::request(resource).unwrap_err(),
            Error::url(fault)
        );
        let refused = ProtectedResource::read(&answer("{}"), resource);
        assert_eq!(refused.unwrap_err(), Error::url(fault));
    }
    let api = "http://api.example";
    let allowed = ProtectedResource::new_allowing_http(api)
        .unwrap()
        .authorization_server("http://id.example");
    let document = allowed.document().unwrap();
    let read = ProtectedResource::read_allowing_http(&answer(&document), api).unwrap();
    assert_eq!(read.authorization_servers(), ["http://id.example"]);
    let request = ProtectedResource::request_allowing_http(api).unwrap();
    assert_eq!(request.url.expose().as_str(), allowed.metadata_url());
    assert!(ProtectedResource::request_allowing_http("ftp://a").is_err());
}

#[test]
fn what_cannot_be_said_is_refused_as_the_document_is_written() {
    let api = || ProtectedResource::new(API).unwrap();
    assert_eq!(
        api().authorization_server("http://id.example").document(),
        Err(Error::url(Fault::Plain).at_endpoint(SERVERS))
    );
    for refused in [
        api().scope("a b"),
        api().scope("a").scope(""),
        api().bearer_method("Header"),
        api().bearer_method("header").bearer_method("cookie"),
    ] {
        assert_eq!(
            refused.document(),
            Err(Error::new(Reason::Setting)),
            "{refused:?}"
        );
    }
    let query = api().bearer_method("query").document().unwrap();
    assert!(query.contains(r#"["query"]"#), "{query}");
}
