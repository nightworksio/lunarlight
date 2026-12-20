use lunarlight_http::structured::parse_item;
use lunarlight_secret::Secret;

use super::*;

impl Component {
    /// Its value in `message`, shown.
    fn shown(&self, message: &Message<'_>) -> Result<String, BaseError> {
        self.value(message)
            .map(|value| value.expose().as_str().to_owned())
    }
}

fn identifier(text: &str) -> Item {
    parse_item(text).unwrap()
}

fn request(headers: &Headers) -> Message<'_> {
    Message::Request(Request {
        method: "GET",
        target: "http://www.example.com:8080/path/to?a=1#frag",
        headers,
    })
}

/// RFC 9421, section 2.1: the fields its examples read.
fn example() -> Headers {
    Headers::received([
        ("Host", "www.example.com"),
        ("Date", "Tue, 20 Apr 2021 02:07:56 GMT"),
        ("X-OWS-Header", "   Leading and trailing whitespace.   "),
        ("X-Obs-Fold-Header", "Obsolete\r\n    line folding."),
        ("Cache-Control", "max-age=60"),
        ("Cache-Control", "   must-revalidate"),
        ("Example-Dict", " a=1,    b=2;x=1;y=2,   c=(a   b   c)"),
        ("X-Empty-Header", ""),
        ("Example-Header", "value, with, lots"),
        ("Example-Header", "of, commas"),
    ])
}

#[test]
fn a_field_s_lines_are_trimmed_unfolded_and_joined_as_rfc_9421_s_examples_are() {
    let headers = example();
    let message = request(&headers);
    for (component, value) in [
        (Component::field("Host"), "www.example.com"),
        (Component::field("date"), "Tue, 20 Apr 2021 02:07:56 GMT"),
        (
            Component::field("x-ows-header"),
            "Leading and trailing whitespace.",
        ),
        (
            Component::field("x-obs-fold-header"),
            "Obsolete line folding.",
        ),
        (
            Component::field("cache-control"),
            "max-age=60, must-revalidate",
        ),
        (
            Component::field("example-dict"),
            "a=1,    b=2;x=1;y=2,   c=(a   b   c)",
        ),
        (Component::field("x-empty-header"), ""),
        (
            Component::field("example-header"),
            "value, with, lots, of, commas",
        ),
    ] {
        assert_eq!(
            component.shown(&message),
            Ok(value.to_owned()),
            "{component:?}"
        );
    }
}

#[test]
fn a_dictionary_member_is_its_key_s_value_as_rfc_9651_writes_it() {
    let headers = example();
    let message = request(&headers);
    let member = |key: &str| Component::Member {
        field: "example-dict".to_owned(),
        key: key.to_owned(),
    };
    assert_eq!(member("a").shown(&message), Ok("1".to_owned()));
    assert_eq!(member("b").shown(&message), Ok("2;x=1;y=2".to_owned()));
    assert_eq!(member("c").shown(&message), Ok("(a b c)".to_owned()));
    assert_eq!(
        member("d").shown(&message),
        Err(BaseError::Missing {
            component: "example-dict".to_owned()
        })
    );
    let not_one = Component::Member {
        field: "date".to_owned(),
        key: "a".to_owned(),
    };
    assert_eq!(
        not_one.shown(&message),
        Err(BaseError::NotADictionary {
            component: "date".to_owned()
        })
    );
    let absent = Component::Member {
        field: "x-none".to_owned(),
        key: "a".to_owned(),
    };
    assert_eq!(
        absent.shown(&message),
        Err(BaseError::Missing {
            component: "x-none".to_owned()
        })
    );
}

#[test]
fn each_line_of_a_field_as_a_byte_sequence_is_rfc_9421_s_example() {
    let headers = example();
    let message = request(&headers);
    assert_eq!(
        Component::Bytes("example-header".to_owned()).shown(&message),
        Ok(":dmFsdWUsIHdpdGgsIGxvdHM=:, :b2YsIGNvbW1hcw==:".to_owned())
    );
    let folded = Headers::received([("X-A", " one\r\ntwo ")]);
    assert_eq!(
        Component::Bytes("x-a".to_owned()).shown(&request(&folded)),
        Ok(":b25lDQp0d28=:".to_owned())
    );
    assert_eq!(
        Component::Bytes("x-b".to_owned()).shown(&request(&folded)),
        Err(BaseError::Missing {
            component: "x-b".to_owned()
        })
    );
}

#[test]
fn derived_parts_read_the_target_as_rfc_9421_derives_them() {
    let headers = Headers::new();
    let message = request(&headers);
    for (component, value) in [
        (
            Component::TargetUri,
            "http://www.example.com:8080/path/to?a=1",
        ),
        (Component::Authority, "www.example.com:8080"),
        (Component::Scheme, "http"),
        (Component::Path, "/path/to"),
        (Component::Query, "?a=1"),
        (Component::Method, "GET"),
    ] {
        assert_eq!(
            component.shown(&message),
            Ok(value.to_owned()),
            "{component:?}"
        );
    }
    let bare = Message::Request(Request {
        method: "GET",
        target: "https://example.com",
        headers: &headers,
    });
    assert_eq!(Component::Query.shown(&bare), Ok("?".to_owned()));
    assert_eq!(Component::Path.shown(&bare), Ok("/".to_owned()));
}

#[test]
fn a_target_that_cannot_be_read_derives_nothing_but_the_method() {
    let headers = Headers::new();
    let message = Message::Request(Request {
        method: "GET",
        target: "https://user:pass@example.com/",
        headers: &headers,
    });
    assert_eq!(Component::Method.shown(&message), Ok("GET".to_owned()));
    for component in [
        Component::TargetUri,
        Component::Authority,
        Component::Scheme,
        Component::Path,
        Component::Query,
    ] {
        assert_eq!(
            component.shown(&message),
            Err(BaseError::Target),
            "{component:?}"
        );
    }
}

#[test]
fn a_request_has_no_status_and_a_response_no_request_parts_of_its_own() {
    let headers = Headers::received([("X-A", "one")]);
    let missing = |name: &str| {
        Err(BaseError::Missing {
            component: name.to_owned(),
        })
    };
    assert_eq!(
        Component::Status.shown(&request(&headers)),
        missing("@status")
    );
    assert_eq!(
        Component::Method.of_request().shown(&request(&headers)),
        missing("@method")
    );
    let response = Message::Response {
        status: 404,
        headers: &headers,
        request: None,
    };
    assert_eq!(Component::Status.shown(&response), Ok("404".to_owned()));
    assert_eq!(
        Component::field("x-a").shown(&response),
        Ok("one".to_owned())
    );
    assert_eq!(Component::Method.shown(&response), missing("@method"));
    assert_eq!(Component::Path.shown(&response), missing("@path"));
    assert_eq!(
        Component::Method.of_request().shown(&response),
        missing("@method")
    );
    let answered = Headers::received([("X-B", "two")]);
    let response = Message::Response {
        status: 404,
        headers: &headers,
        request: Some(Request {
            method: "PUT",
            target: "https://example.com/x",
            headers: &answered,
        }),
    };
    assert_eq!(
        Component::Method.of_request().shown(&response),
        Ok("PUT".to_owned())
    );
    assert_eq!(
        Component::field("x-b").of_request().shown(&response),
        Ok("two".to_owned())
    );
    assert_eq!(Component::field("x-b").shown(&response), missing("x-b"));
}

#[test]
fn a_line_break_that_is_no_folding_is_refused() {
    for value in [
        "one\r\nforged: line",
        "one\nforged",
        "one\rforged",
        "one\r\n\r\n two",
        "one\r\n two\nthree",
    ] {
        let headers = Headers::received([("X-A", value)]);
        assert_eq!(
            Component::field("x-a").shown(&request(&headers)),
            Err(BaseError::Broken {
                component: "x-a".to_owned()
            }),
            "{value:?}"
        );
    }
    let method = Message::Request(Request {
        method: "GET\nX",
        target: "https://example.com/",
        headers: &Headers::new(),
    });
    assert_eq!(
        Component::Method.shown(&method),
        Err(BaseError::Broken {
            component: "@method".to_owned()
        })
    );
}

#[test]
fn obsolete_folding_is_one_space_whatever_space_is_around_it() {
    for (value, unfolded) in [
        ("a \t\r\n \t b", "a b"),
        ("a\n\tb\r\n c", "a b c"),
        ("plain", "plain"),
    ] {
        let headers = Headers::received([("X-A", value)]);
        assert_eq!(
            Component::field("x-a").shown(&request(&headers)),
            Ok(unfolded.to_owned()),
            "{value:?}"
        );
    }
}

#[test]
fn every_part_reads_back_from_its_identifier() {
    for component in [
        Component::Method,
        Component::TargetUri,
        Component::Authority,
        Component::Scheme,
        Component::Path,
        Component::Query,
        Component::Status,
        Component::field("content-digest"),
        Component::Member {
            field: "example-dict".to_owned(),
            key: "a".to_owned(),
        },
        Component::Bytes("example-header".to_owned()),
        Component::Method.of_request(),
        Component::field("content-digest").of_request(),
        Component::Bytes("x".to_owned()).of_request(),
        Component::Member {
            field: "d".to_owned(),
            key: "k".to_owned(),
        }
        .of_request(),
    ] {
        assert_eq!(
            Component::from_identifier(&component.identifier()),
            Some(component.clone()),
            "{component:?}"
        );
    }
    assert_eq!(
        Component::field("x")
            .of_request()
            .identifier()
            .write()
            .as_deref(),
        Ok("\"x\";req")
    );
    assert_eq!(
        Component::Member {
            field: "d".to_owned(),
            key: "k".to_owned()
        }
        .of_request()
        .identifier()
        .write()
        .as_deref(),
        Ok("\"d\";key=\"k\";req")
    );
    assert_eq!(
        Component::Bytes("x".to_owned())
            .identifier()
            .write()
            .as_deref(),
        Ok("\"x\";bs")
    );
}

#[test]
fn an_identifier_in_any_parameter_order_names_the_same_part() {
    assert_eq!(
        Component::from_identifier(&identifier(r#""d";req;key="k""#)),
        Some(
            Component::Member {
                field: "d".to_owned(),
                key: "k".to_owned()
            }
            .of_request()
        )
    );
    assert_eq!(
        Component::from_identifier(&identifier(r#""x";req;bs"#)),
        Some(Component::Bytes("x".to_owned()).of_request())
    );
}

#[test]
fn an_identifier_this_crate_does_not_derive_names_nothing() {
    for written in [
        r#""@request-target""#,
        r#""@query-param";name="Pet""#,
        r#""@unknown""#,
        r#""Upper""#,
        r#""""#,
        r#""a b""#,
        "1",
        "token",
        r#""x";sf"#,
        r#""x";tr"#,
        r#""x";req=?0"#,
        r#""x";bs=?0"#,
        r#""x";key=1"#,
        r#""x";key="a";bs"#,
        r#""@method";key="a""#,
        r#""@method";bs"#,
        r#""@status";req"#,
    ] {
        assert_eq!(
            Component::from_identifier(&identifier(written)),
            None,
            "{written}"
        );
    }
    let twice = Item {
        bare: Bare::String("x".to_owned()),
        parameters: vec![
            ("req".to_owned(), Bare::Boolean(true)),
            ("req".to_owned(), Bare::Boolean(true)),
        ],
    };
    assert_eq!(Component::from_identifier(&twice), None);
    let bs_twice = Item {
        bare: Bare::String("x".to_owned()),
        parameters: vec![
            ("bs".to_owned(), Bare::Boolean(true)),
            ("bs".to_owned(), Bare::Boolean(true)),
        ],
    };
    assert_eq!(Component::from_identifier(&bs_twice), None);
    let key_twice = Item {
        bare: Bare::String("x".to_owned()),
        parameters: vec![
            ("key".to_owned(), Bare::String("a".to_owned())),
            ("key".to_owned(), Bare::String("b".to_owned())),
        ],
    };
    assert_eq!(Component::from_identifier(&key_twice), None);
}

#[test]
fn a_field_is_named_in_lower_case() {
    assert_eq!(
        Component::field("Content-Type"),
        Component::Field("content-type".to_owned())
    );
    assert_eq!(Component::field("Content-Type").name(), "content-type");
    assert_eq!(Component::Status.of_request().name(), "@status");
}

#[test]
fn a_field_s_combined_value_is_what_its_component_covers() {
    let headers = example();
    for name in [
        "cache-control",
        "X-Obs-Fold-Header",
        "example-header",
        "x-empty-header",
    ] {
        assert_eq!(
            combined(&headers, name).map(|value| value.expose().as_str().to_owned()),
            Component::field(name).shown(&request(&headers)).ok(),
            "{name}"
        );
    }
    assert!(combined(&headers, "x-absent").is_none());
}

#[test]
fn a_value_is_a_secret_where_a_line_it_is_made_of_is_one() {
    let mut headers = Headers::new();
    headers.add("x-plain", SecretText::plain("a"));
    headers.add("example-dict", SecretText::plain("a=1"));
    headers.add("authorization", SecretText::secret(Secret::new("Bearer t")));
    headers.add("example-dict", SecretText::secret(Secret::new("b=2")));
    let message = request(&headers);
    let field = |name: &str| Component::field(name).value(&message).unwrap();
    assert!(!field("x-plain").holds_secret());
    assert!(field("authorization").holds_secret());
    assert_eq!(field("authorization").to_string(), "[REDACTED]");
    assert!(field("example-dict").holds_secret());
    let member = Component::Member {
        field: "example-dict".to_owned(),
        key: "a".to_owned(),
    };
    assert!(member.value(&message).unwrap().holds_secret());
    assert!(
        Component::Bytes("authorization".to_owned())
            .value(&message)
            .unwrap()
            .holds_secret()
    );
    assert!(!Component::Method.value(&message).unwrap().holds_secret());
    assert!(combined(&headers, "authorization").unwrap().holds_secret());
    assert!(!combined(&headers, "x-plain").unwrap().holds_secret());
}
