use lunarlight_http::{PathTemplate, ShownHeaders};

use super::*;
use crate::log::Logs;
use crate::pipeline::Limits;

/// The application's context in these tests: a name it holds.
struct Context {
    name: &'static str,
}

impl Holds<String> for Context {
    fn part(&self) -> String {
        self.name.to_owned()
    }
}

/// The context these tests hand each extractor.
fn context() -> Arc<Context> {
    Arc::new(Context { name: "notes" })
}

/// A `method` of `uri` with `body`, as the route of `template` answers it.
fn incoming(method: Method, uri: &str, template: &str, body: &[u8]) -> Incoming {
    let (parts, ()) = http::Request::builder()
        .method(method)
        .uri(uri)
        .header("x-seen", "yes")
        .body(())
        .unwrap()
        .into_parts();
    let template = PathTemplate::new(template).unwrap();
    let values = template
        .matches(parts.uri.path())
        .unwrap()
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let logger = Logger::new(
        Arc::new(Logs::new()),
        Some(RequestId("r-1".to_owned())),
        None,
    );
    let limits = Limits::new();
    Incoming::new(
        parts,
        body.to_vec().into(),
        Some(Arc::new(template)),
        values,
        logger,
        limits,
        Arc::new(ShownHeaders::STANDARD),
    )
}

/// A `GET` of `uri` that the route of `template` answers, with no body.
fn get(uri: &str, template: &str) -> Incoming {
    incoming(Method::GET, uri, template, b"")
}

/// What `T` takes from `incoming`.
fn taken<T: Extract<Context>>(incoming: &Incoming) -> Result<T, T::Refused> {
    T::extract(incoming, &context())
}

#[test]
fn a_part_is_what_the_context_holds_and_the_whole_is_the_context() {
    let request = get("/", "/");
    let Ok(Part(name)) = taken::<Part<String>>(&request);
    assert_eq!(name, "notes");
    let shared = context();
    let Ok(whole) = <Arc<Context> as Extract<Context>>::extract(&request, &shared);
    assert!(Arc::ptr_eq(&whole, &shared));
}

#[test]
fn the_method_target_version_and_headers_are_the_request_s() {
    let request = incoming(Method::PUT, "/a?b=c", "/a", b"");
    let Ok(method) = taken::<Method>(&request);
    assert_eq!(method, Method::PUT);
    let Ok(uri) = taken::<Uri>(&request);
    assert_eq!(uri, "/a?b=c");
    let Ok(version) = taken::<Version>(&request);
    assert_eq!(version, Version::HTTP_11);
    let (parts, ()) = http::Request::builder()
        .version(Version::HTTP_2)
        .body(())
        .unwrap()
        .into_parts();
    let second = Incoming::new(
        parts,
        Body::default(),
        None,
        Vec::new(),
        Logger::new(Arc::new(Logs::new()), None, None),
        Limits::new(),
        Arc::new(ShownHeaders::STANDARD),
    );
    let Ok(version) = taken::<Version>(&second);
    assert_eq!(version, Version::HTTP_2);
    assert_eq!(second.template().map(PathTemplate::as_str), None);
    assert_eq!(
        format!("{second:?}"),
        "Incoming { method: GET, template: None, .. }"
    );
    let Ok(headers) = taken::<HeaderMap>(&request);
    assert_eq!(headers.get("x-seen").unwrap(), "yes");
    let Ok(received) = taken::<Headers>(&request);
    assert_eq!(received.get("x-seen").unwrap().expose().as_str(), "yes");
}

#[test]
fn a_path_s_values_are_decoded_by_their_names() {
    let request = get("/notes/caf%C3%A9/7", "/notes/{name}/{id}");
    let path = taken::<Path>(&request).unwrap();
    assert_eq!(path.get("name"), Some("café"));
    assert_eq!(path.get("id"), Some("7"));
    assert_eq!(path.get("other"), None);
    let values: Vec<(&str, &str)> = path.values().collect();
    assert_eq!(values, [("name", "café"), ("id", "7")]);
    let climbed = get("/notes/..%2F..%2Fetc%5Cx", "/notes/{name}");
    let path = taken::<Path>(&climbed).unwrap();
    assert_eq!(path.get("name"), Some("../../etc\\x"));
}

#[test]
fn a_path_value_that_does_not_decode_to_text_refuses_the_request() {
    for uri in [
        "/notes/100%",
        "/notes/%FF",
        "/notes/%zz",
        "/notes/a%00",
        "/notes/a%0D%0Ab",
        "/notes/%7F",
        "/notes/%C2%85",
    ] {
        assert_eq!(
            taken::<Path>(&get(uri, "/notes/{id}")),
            Err(Refusal::Parameter {
                name: "id".to_owned()
            }),
            "{uri}"
        );
    }
}

#[test]
fn a_query_is_read_as_a_form() {
    let request = get("/?a=1&b=two+words&a=3&flag&&c=%26%3D%2B&=empty", "/");
    let query = taken::<Query>(&request).unwrap();
    assert_eq!(query.all("a").collect::<Vec<_>>(), ["1", "3"]);
    assert_eq!(query.get("b"), Ok(Some("two words")));
    assert_eq!(query.get("flag"), Ok(Some("")));
    assert_eq!(query.get("c"), Ok(Some("&=+")));
    assert_eq!(query.get(""), Ok(Some("empty")));
    assert_eq!(query.get("d"), Ok(None));
    assert_eq!(query.repeated(), Some("a"));
    let pairs: Vec<(&str, &str)> = query.pairs().collect();
    assert_eq!(
        pairs,
        [
            ("a", "1"),
            ("b", "two words"),
            ("a", "3"),
            ("flag", ""),
            ("c", "&=+"),
            ("", "empty")
        ]
    );
}

#[test]
fn a_name_given_twice_is_refused_where_one_value_is_asked() {
    let query = taken::<Query>(&get("/?page=1&size=2&page=2", "/")).unwrap();
    let repeated = Err(Refusal::Repeated {
        name: "page".to_owned(),
    });
    assert_eq!(query.get("page"), repeated.clone().map(|(): ()| None));
    assert_eq!(query.parse::<u32>("page"), repeated.clone().map(|(): ()| 0));
    assert_eq!(
        query.parse_optional::<u32>("page"),
        repeated.map(|(): ()| None)
    );
    assert_eq!(query.parse::<u32>("size"), Ok(2));
    assert_eq!(query.repeated(), Some("page"));
}

#[test]
fn a_request_with_no_query_has_one_with_no_pairs() {
    let query = taken::<Query>(&get("/", "/")).unwrap();
    assert_eq!(query, Query::default());
    assert_eq!(query.pairs().count(), 0);
    assert_eq!(query.repeated(), None);
}

#[test]
fn a_query_value_is_read_as_what_is_asked() {
    let query = taken::<Query>(&get("/?page=2&size=big", "/")).unwrap();
    assert_eq!(query.parse::<u32>("page"), Ok(2));
    assert_eq!(query.parse_optional::<u32>("page"), Ok(Some(2)));
    assert_eq!(query.parse_optional::<u32>("after"), Ok(None));
    assert_eq!(
        query.parse::<u32>("after"),
        Err(Refusal::Missing {
            name: "after".to_owned()
        })
    );
    let unreadable = Err(Refusal::Unreadable {
        name: "size".to_owned(),
    });
    assert_eq!(query.parse::<u32>("size"), unreadable);
    assert_eq!(query.parse_optional::<u32>("size"), unreadable.map(Some));
}

#[test]
fn a_query_that_does_not_decode_to_text_refuses_the_request() {
    for uri in [
        "/?a=100%",
        "/?a=%FF",
        "/?%zz=1",
        "/?a=%E2%82&b=%AC",
        "/?a+%=1",
    ] {
        assert_eq!(taken::<Query>(&get(uri, "/")), Err(Refusal::Query), "{uri}");
    }
}

#[test]
fn a_query_of_more_fields_than_a_form_is_read_with_refuses_the_request() {
    let most = lunarlight_http::form::Limits::new().most_fields();
    let fields = |count: usize| format!("/?{}", "a=1&".repeat(count));
    assert!(taken::<Query>(&get(&fields(most), "/")).is_ok());
    let over = taken::<Query>(&get(&fields(most.saturating_add(1)), "/"));
    assert_eq!(over, Err(Refusal::Query));
}

#[test]
fn a_body_is_taken_as_bytes_or_as_text() {
    let request = incoming(Method::POST, "/", "/", "café".as_bytes());
    let Ok(bytes) = taken::<Body>(&request);
    assert_eq!(bytes.as_ref(), "café".as_bytes());
    assert_eq!(taken::<Text>(&request), Ok(Text("café".to_owned())));
    let binary = incoming(Method::POST, "/", "/", &[0xFF, 0x00]);
    assert_eq!(taken::<Text>(&binary), Err(Refusal::Text));
}

#[test]
fn a_body_is_the_request_s_own_and_handed_over_without_a_copy() {
    let request = incoming(Method::POST, "/", "/", b"sent");
    let held = request.body().as_ptr();
    let Ok(body) = taken::<Body>(&request);
    let Ok(whole) = taken::<Request<Body>>(&request);
    assert_eq!(body.as_ptr(), held);
    assert_eq!(whole.body().as_ptr(), held);
    // While another holds it, what is handed over is a copy.
    let copied = body.clone().into_vec();
    assert_ne!(copied.as_ptr(), held);
    assert_eq!(copied, b"sent");
    // A handler runs once the request is let go of, and the bytes are its.
    drop((request, whole));
    let bytes = body.into_vec();
    assert_eq!(bytes.as_ptr(), held);
}

#[test]
fn a_request_is_taken_whole() {
    let request = incoming(Method::PATCH, "/a?b=c", "/a", b"sent");
    let Ok(whole) = taken::<Request<Body>>(&request);
    assert_eq!(whole.method(), Method::PATCH);
    assert_eq!(whole.uri(), "/a?b=c");
    assert_eq!(whole.version(), Version::HTTP_11);
    assert_eq!(whole.headers(), request.headers());
    assert_eq!(whole.headers()["x-seen"], "yes");
    assert_eq!(whole.body().as_ref(), b"sent");
    let mut beside = get("/", "/");
    beside.parts_mut().extensions.insert(7_u8);
    let Ok(whole) = taken::<Request<Body>>(&beside);
    assert_eq!(whole.extensions().get::<u8>(), Some(&7));
}

#[test]
fn what_may_carry_a_credential_shows_its_names_or_its_length_alone() {
    let path = taken::<Path>(&get("/reset/s3cret", "/reset/{key}")).unwrap();
    assert_eq!(format!("{path:?}"), r#"Path(["key"])"#);
    let query = taken::<Query>(&get("/?code=s3cret", "/")).unwrap();
    assert_eq!(format!("{query:?}"), r#"Query(["code"])"#);
    assert_eq!(
        format!("{:?}", Body::from(b"s3cret".to_vec())),
        "Body(6 bytes)"
    );
    assert_eq!(format!("{:?}", Text("s3cret".to_owned())), "Text(6 bytes)");
    let request = incoming(
        Method::POST,
        "/reset/s3cret?code=s3cret",
        "/reset/{key}",
        b"s3cret",
    );
    let shown = format!("{request:?}");
    assert_eq!(
        shown,
        r#"Incoming { method: POST, template: Some("/reset/{key}"), .. }"#
    );
}

#[test]
fn a_request_s_id_and_logger_are_its_own() {
    let request = get("/", "/");
    let Ok(id) = taken::<Option<RequestId>>(&request);
    assert_eq!(id.as_ref().map(RequestId::as_str), Some("r-1"));
    let Ok(logger) = taken::<Logger>(&request);
    assert_eq!(logger.id(), id.as_ref());
}

#[test]
fn a_request_gives_each_parameter_its_value_as_written() {
    let request = get("/notes/caf%C3%A9", "/notes/{name}");
    assert_eq!(request.value("name"), Some("caf%C3%A9"));
    assert_eq!(request.value("other"), None);
    assert_eq!(
        request.template().map(PathTemplate::as_str),
        Some("/notes/{name}")
    );
    assert_eq!(request.body(), b"");
    assert!(request.extensions().is_empty());
}
