use lunarlight_http::{Headers, Response, cookies};
use lunarlight_said::Says as _;
use serde_json::{Value as Json, json};

use super::*;

/// The request payload a function URL hands a function, as Lambda's
/// developer guide documents it.
fn function_url() -> Json {
    json!({
        "version": "2.0",
        "routeKey": "$default",
        "rawPath": "/my/path",
        "rawQueryString": "parameter1=value1&parameter1=value2&parameter2=value",
        "cookies": ["cookie1", "cookie2"],
        "headers": { "header1": "value1", "header2": "value1,value2" },
        "queryStringParameters": { "parameter1": "value1,value2", "parameter2": "value" },
        "requestContext": {
            "accountId": "123456789012",
            "apiId": "<urlid>",
            "authentication": null,
            "authorizer": {
                "iam": {
                    "accessKey": "AKIA...",
                    "accountId": "111122223333",
                    "callerId": "AIDA...",
                    "cognitoIdentity": null,
                    "principalOrgId": null,
                    "userArn": "arn:aws:iam::111122223333:user/example-user",
                    "userId": "AIDA..."
                }
            },
            "domainName": "<url-id>.lambda-url.us-west-2.on.aws",
            "domainPrefix": "<url-id>",
            "http": {
                "method": "POST",
                "path": "/my/path",
                "protocol": "HTTP/1.1",
                "sourceIp": "123.123.123.123",
                "userAgent": "agent"
            },
            "requestId": "id",
            "routeKey": "$default",
            "stage": "$default",
            "time": "12/Mar/2020:19:03:58 +0000",
            "timeEpoch": 1_583_348_638_390_u64
        },
        "body": "Hello from client!",
        "pathParameters": null,
        "isBase64Encoded": false,
        "stageVariables": null
    })
}

fn read(event: &Json) -> Result<RequestPayload, PayloadError> {
    RequestPayload::read(event.to_string().as_bytes())
}

fn headers_of(request: &RequestPayload) -> Vec<(String, String)> {
    request
        .headers()
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().to_string()))
        .collect()
}

fn written(text: &SecretText) -> Json {
    serde_json::from_str(text.expose().as_str()).unwrap()
}

#[test]
fn a_function_url_s_documented_request_is_read_with_its_cookies_as_a_header() {
    let request = read(&function_url()).unwrap();
    assert_eq!(request.method(), "POST");
    assert_eq!(request.http_method(), Some(Method::Post));
    assert_eq!(request.path(), "/my/path");
    assert_eq!(
        request.query(),
        Some("parameter1=value1&parameter1=value2&parameter2=value")
    );
    assert_eq!(
        headers_of(&request),
        [
            ("header1".to_owned(), "value1".to_owned()),
            ("header2".to_owned(), "value1,value2".to_owned()),
            ("cookie".to_owned(), "cookie1; cookie2".to_owned()),
        ]
    );
    assert_eq!(request.body(), b"Hello from client!");
    assert_eq!(
        request.source_ip(),
        Some("123.123.123.123".parse().unwrap())
    );
    assert_eq!(request.request_id(), Some("id"));
    let target = request.target().unwrap();
    assert_eq!(target.path(), "/my/path");
    assert_eq!(
        target.query(),
        Some("parameter1=value1&parameter1=value2&parameter2=value")
    );
}

#[test]
fn cookies_are_read_as_a_server_reads_a_cookie_header() {
    let mut event = function_url();
    event["cookies"] = json!(["session=s3cr3t", "theme=dark"]);
    let request = read(&event).unwrap();
    let header = request.headers().get("Cookie").unwrap();
    let pairs: Vec<(String, String)> = cookies(&header.expose())
        .into_iter()
        .map(|(name, value)| (name, value.expose().clone()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("session".to_owned(), "s3cr3t".to_owned()),
            ("theme".to_owned(), "dark".to_owned()),
        ]
    );
    assert!(!format!("{request:?}").contains("s3cr3t"));
    for none in [json!([]), json!(null)] {
        event["cookies"] = none;
        assert_eq!(read_cookie(&event), None);
    }
    event.as_object_mut().unwrap().remove("cookies");
    assert_eq!(read_cookie(&event), None);
    event["headers"]["Cookie"] = json!("a=1");
    event["cookies"] = json!(["b=2"]);
    let request = read(&event).unwrap();
    let all: Vec<String> = request
        .headers()
        .all("cookie")
        .map(|value| value.expose().to_string())
        .collect();
    assert_eq!(all, ["a=1; b=2"]);
    assert_eq!(request.headers().iter().last().unwrap().0, "cookie");
    event.as_object_mut().unwrap().remove("cookies");
    assert_eq!(read_cookie(&event).as_deref(), Some("a=1"));
}

fn read_cookie(event: &Json) -> Option<String> {
    let request = read(event).unwrap();
    request
        .headers()
        .get("cookie")
        .map(|value| value.expose().to_string())
}

#[test]
fn an_http_api_s_documented_request_is_read_and_its_context_passed_over() {
    let event = json!({
        "version": "2.0",
        "routeKey": "$default",
        "rawPath": "/my/path",
        "rawQueryString": "parameter1=value1&parameter1=value2&parameter2=value",
        "cookies": ["cookie1", "cookie2"],
        "headers": { "header1": "value1", "header2": "value1,value2" },
        "queryStringParameters": { "parameter1": "value1,value2", "parameter2": "value" },
        "requestContext": {
            "accountId": "123456789012",
            "apiId": "api-id",
            "authentication": {
                "clientCert": {
                    "clientCertPem": "CERT_CONTENT",
                    "subjectDN": "www.example.com",
                    "issuerDN": "Example issuer",
                    "serialNumber": "a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1:a1",
                    "validity": {
                        "notBefore": "May 28 12:30:02 2019 GMT",
                        "notAfter": "Aug  5 09:36:04 2021 GMT"
                    }
                }
            },
            "authorizer": {
                "jwt": {
                    "claims": { "claim1": "value1", "claim2": "value2" },
                    "scopes": ["scope1", "scope2"]
                }
            },
            "domainName": "id.execute-api.us-east-1.amazonaws.com",
            "domainPrefix": "id",
            "http": {
                "method": "POST",
                "path": "/my/path",
                "protocol": "HTTP/1.1",
                "sourceIp": "192.0.2.1",
                "userAgent": "agent"
            },
            "requestId": "id",
            "routeKey": "$default",
            "stage": "$default",
            "time": "12/Mar/2020:19:03:58 +0000",
            "timeEpoch": 1_583_348_638_390_u64
        },
        "body": "Hello from Lambda",
        "pathParameters": { "parameter1": "value1" },
        "isBase64Encoded": false,
        "stageVariables": { "stageVariable1": "value1", "stageVariable2": "value2" }
    });
    let request = read(&event).unwrap();
    assert_eq!(request.body(), b"Hello from Lambda");
    assert_eq!(request.source_ip(), Some("192.0.2.1".parse().unwrap()));
    assert_eq!(request.headers().iter().count(), 3);
}

#[test]
fn a_request_carries_its_query_only_where_it_has_one() {
    let carried = |query: Json| {
        let event = json!({
            "version": "2.0",
            "requestContext": { "http": { "method": "GET" } },
            "rawQueryString": query,
        });
        read(&event).unwrap().query().map(str::to_owned)
    };
    assert_eq!(carried(json!("page=2")).as_deref(), Some("page=2"));
    assert_eq!(carried(json!("")), None);
    assert_eq!(carried(json!(null)), None);
}

#[test]
fn what_lambda_leaves_out_is_read_as_empty() {
    let request = read(&json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "OPTIONS" } },
    }))
    .unwrap();
    assert_eq!(request.method(), "OPTIONS");
    assert_eq!(request.http_method(), None);
    assert_eq!(request.path(), "/");
    assert_eq!(request.query(), None);
    assert_eq!(request.headers(), &Headers::new());
    assert_eq!(request.body(), b"");
    assert_eq!(request.source_ip(), None);
    assert_eq!(request.request_id(), None);
    assert_eq!(request.target().unwrap().as_str(), "/");
    let nulls = read(&json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "GET", "sourceIp": null }, "requestId": null },
        "rawPath": null,
        "headers": null,
        "body": null,
        "isBase64Encoded": null,
    }))
    .unwrap();
    assert_eq!(nulls.path(), "/");
    assert_eq!(nulls.body(), b"");
    for (method, known) in [
        ("GET", Method::Get),
        ("HEAD", Method::Head),
        ("POST", Method::Post),
        ("PUT", Method::Put),
        ("PATCH", Method::Patch),
        ("DELETE", Method::Delete),
    ] {
        let event = json!({ "version": "2.0", "requestContext": { "http": { "method": method } } });
        assert_eq!(read(&event).unwrap().http_method(), Some(known));
    }
}

#[test]
fn a_body_in_base64_is_read_as_its_bytes() {
    let mut event = function_url();
    event["body"] = json!("/wABAg==");
    event["isBase64Encoded"] = json!(true);
    assert_eq!(read(&event).unwrap().body(), [0xff, 0x00, 0x01, 0x02]);
    event["body"] = json!("not base64!");
    assert_eq!(read(&event), Err(PayloadError::Malformed));
    event["isBase64Encoded"] = json!(false);
    assert_eq!(read(&event).unwrap().body(), b"not base64!");
}

#[test]
fn an_event_that_is_no_http_request_of_payload_2_is_said_to_be_none() {
    for event in [
        json!({ "source": "aws.events", "detail-type": "Scheduled Event" }),
        json!({ "Records": [] }),
        json!({ "version": "1.0", "httpMethod": "GET", "path": "/" }),
        json!({ "version": "1.0", "requestContext": { "http": { "method": "GET" } } }),
        json!({ "requestContext": { "http": { "method": "GET" } } }),
        json!({ "version": 2, "requestContext": { "http": { "method": "GET" } } }),
        json!({ "version": "2.0" }),
        json!({ "version": "2.0", "requestContext": [] }),
        json!({ "version": "2.0", "requestContext": { "http": "GET" } }),
        json!({ "version": "2.0", "requestContext": { "http": { "method": 1 } } }),
        json!([]),
        json!("2.0"),
    ] {
        assert_eq!(read(&event), Err(PayloadError::NotHttp), "{event}");
    }
}

#[test]
fn a_member_of_another_type_than_lambda_writes_is_malformed() {
    let base = || json!({ "version": "2.0", "requestContext": { "http": { "method": "GET" } } });
    let cases: [(&str, Json); 12] = [
        ("rawPath", json!(1)),
        ("rawQueryString", json!(["a"])),
        ("headers", json!(["a"])),
        ("headers", json!({ "a": 1 })),
        ("headers", json!({ "a": ["1", "2"] })),
        ("cookies", json!("a=1")),
        ("cookies", json!([1])),
        ("body", json!({})),
        ("isBase64Encoded", json!("true")),
        ("isBase64Encoded", json!(1)),
        (
            "requestContext",
            json!({ "http": { "method": "GET", "sourceIp": "here" } }),
        ),
        (
            "requestContext",
            json!({ "http": { "method": "GET", "sourceIp": 1 } }),
        ),
    ];
    for (key, value) in cases {
        let mut event = base();
        event[key] = value;
        assert_eq!(read(&event), Err(PayloadError::Malformed), "{event}");
    }
    let mut event = base();
    event["requestContext"]["requestId"] = json!(7);
    assert_eq!(read(&event), Err(PayloadError::Malformed));
    for method in ["", "get", "GE T", "M-SEARCH", "GÉT"] {
        let mut event = base();
        event["requestContext"]["http"]["method"] = json!(method);
        assert_eq!(read(&event), Err(PayloadError::Malformed), "{method}");
    }
    let mut event = base();
    event["requestContext"]["http"]["sourceIp"] = json!("2001:db8::1");
    let address: IpAddr = "2001:db8::1".parse().unwrap();
    assert_eq!(read(&event).unwrap().source_ip(), Some(address));
}

#[test]
fn an_event_that_cannot_be_read_whole_is_refused() {
    assert_eq!(
        RequestPayload::read(b"not json"),
        Err(PayloadError::Unreadable)
    );
    assert_eq!(RequestPayload::read(b""), Err(PayloadError::Unreadable));
    assert_eq!(
        RequestPayload::read(&[0xff, b'{']),
        Err(PayloadError::Unreadable)
    );
    let twice = br#"{"version":"2.0","version":"2.0","requestContext":{"http":{"method":"GET"}}}"#;
    assert_eq!(RequestPayload::read(twice), Err(PayloadError::Repeated));
    let deep_twice = br#"{"version":"2.0","requestContext":{"http":{"method":"GET"},"authorizer":{"a":1,"a":2}}}"#;
    assert_eq!(
        RequestPayload::read(deep_twice),
        Err(PayloadError::Repeated)
    );
    let event = function_url().to_string();
    let exactly = Limits::new().bytes(event.len());
    assert!(RequestPayload::read_within(event.as_bytes(), exactly).is_ok());
    let short = Limits::new().bytes(event.len() - 1);
    assert_eq!(
        RequestPayload::read_within(event.as_bytes(), short),
        Err(PayloadError::TooLarge)
    );
    let shallow = Limits::new().depth(3);
    assert_eq!(
        RequestPayload::read_within(event.as_bytes(), shallow),
        Err(PayloadError::TooDeep)
    );
    assert!(RequestPayload::read_within(event.as_bytes(), Limits::new().depth(4)).is_ok());
    assert_eq!(Limits::default().most_bytes(), 6 * 1024 * 1024);
    assert_eq!(Limits::default().most_depth(), 128);
    let long = " ".repeat(6 * 1024 * 1024 + 1);
    assert_eq!(
        RequestPayload::read(long.as_bytes()),
        Err(PayloadError::TooLarge)
    );
}

#[test]
fn a_request_written_again_is_read_as_itself() {
    let request = read(&function_url()).unwrap();
    let text = request.written();
    assert_eq!(
        written(&text),
        json!({
            "version": "2.0",
            "routeKey": "$default",
            "rawPath": "/my/path",
            "rawQueryString": "parameter1=value1&parameter1=value2&parameter2=value",
            "cookies": ["cookie1", "cookie2"],
            "headers": { "header1": "value1", "header2": "value1,value2" },
            "requestContext": {
                "http": { "method": "POST", "path": "/my/path", "sourceIp": "123.123.123.123" },
                "requestId": "id",
                "routeKey": "$default",
                "stage": "$default"
            },
            "body": "Hello from client!",
            "isBase64Encoded": false
        })
    );
    let again = RequestPayload::read(text.expose().as_bytes()).unwrap();
    assert_eq!(again, request);
    let shown = text.to_string();
    for hidden in ["cookie1", "value1", "/my/path", "Hello from client!"] {
        assert!(!shown.contains(hidden), "{shown}");
    }
    assert!(shown.contains(r#""method":"POST""#), "{shown}");
}

#[test]
fn a_request_written_again_joins_its_headers_and_parts_its_cookies() {
    let event = json!({
        "version": "2.0",
        "requestContext": { "http": { "method": "PUT" } },
        "rawPath": "/a \"b\"",
        "headers": { "Accept": "a", "accept": "b", "content-type": "text/plain", "Cookie": "x=1;y=2 ; ;" },
        "body": "/wA=",
        "isBase64Encoded": true,
    });
    let request = read(&event).unwrap();
    let text = request.written();
    let json = written(&text);
    assert_eq!(
        json["headers"],
        json!({ "accept": "a,b", "content-type": "text/plain" })
    );
    assert_eq!(json["cookies"], json!(["x=1", "y=2"]));
    assert_eq!(json["rawPath"], json!("/a \"b\""));
    assert_eq!(json["rawQueryString"], json!(""));
    assert_eq!(json["body"], json!("/wA="));
    assert_eq!(json["isBase64Encoded"], json!(true));
    assert_eq!(
        json["requestContext"],
        json!({
            "http": { "method": "PUT", "path": "/a \"b\"" },
            "routeKey": "$default",
            "stage": "$default"
        })
    );
    assert!(text.to_string().contains(r#""content-type":"text/plain""#));
    let again = RequestPayload::read(text.expose().as_bytes()).unwrap();
    assert_eq!(again.written(), text);
    let bare =
        read(&json!({ "version": "2.0", "requestContext": { "http": { "method": "GET" } } }))
            .unwrap()
            .written();
    assert!(written(&bare).get("cookies").is_none());
}

#[test]
fn a_target_is_held_to_the_normal_form() {
    let mut event = function_url();
    event["rawPath"] = json!("/a/../b");
    assert!(read(&event).unwrap().target().is_err());
    event["rawPath"] = json!("/b");
    event["rawQueryString"] = json!("");
    assert_eq!(read(&event).unwrap().target().unwrap().as_str(), "/b");
}

#[test]
fn a_request_shows_no_secret() {
    let mut event = function_url();
    event["rawPath"] = json!("/reset/token/abcdef0123456789");
    event["rawQueryString"] = json!("code=hunter2");
    event["headers"]["authorization"] = json!("Bearer hunter2");
    event["body"] = json!("password=hunter2");
    let request = read(&event).unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(!shown.contains("abcdef0123456789"), "{shown}");
    assert!(
        shown.contains("RequestPayload { method: \"POST\""),
        "{shown}"
    );
    assert!(shown.contains("body: 16 bytes"), "{shown}");
    event["body"] = json!("p");
    let shown = format!("{:?}", read(&event).unwrap());
    assert!(shown.contains("body: 1 byte,"), "{shown}");
    assert!(shown.contains("query: Some(\"[REDACTED]\")"), "{shown}");
    event["rawQueryString"] = json!("");
    let shown = format!("{:?}", read(&event).unwrap());
    assert!(shown.contains("query: None"), "{shown}");
    assert!(
        shown.contains("path: \"/reset/token/[REDACTED]\""),
        "{shown}"
    );
    event["rawPath"] = json!("/notes/1");
    let shown = format!("{:?}", read(&event).unwrap());
    assert!(shown.contains("path: \"/notes/1\""), "{shown}");
    event["rawPath"] = json!("me:hunter2@elsewhere/");
    let shown = format!("{:?}", read(&event).unwrap());
    assert!(shown.contains("path: \"[REDACTED]\""), "{shown}");
}

#[test]
fn a_response_is_written_with_its_cookies_apart() {
    let mut headers = Headers::new();
    headers.add("Content-Type", SecretText::plain("application/json"));
    headers.add("My-Custom-Header", SecretText::plain("Custom Value"));
    headers.add(
        "Set-Cookie",
        SecretText::plain("Cookie_1=Value1; Expires=21 Oct 2021 07:48 GMT"),
    );
    headers.add(
        "set-cookie",
        SecretText::secret(Secret::new("Cookie_2=Value2; Max-Age=78000")),
    );
    let answer = Response::new(201, headers, r#"{"message":"Hello, world!"}"#);
    let text = response(&answer).unwrap();
    assert_eq!(
        written(&text),
        json!({
            "statusCode": 201,
            "headers": {
                "content-type": "application/json",
                "my-custom-header": "Custom Value"
            },
            "cookies": [
                "Cookie_1=Value1; Expires=21 Oct 2021 07:48 GMT",
                "Cookie_2=Value2; Max-Age=78000"
            ],
            "body": "{\"message\":\"Hello, world!\"}",
            "isBase64Encoded": false
        })
    );
    let shown = text.to_string();
    assert!(
        !shown.contains("Value1") && !shown.contains("Value2"),
        "{shown}"
    );
    assert!(!shown.contains("Hello"), "{shown}");
    assert!(shown.starts_with(r#"{"statusCode":201,"headers":{"content-type":"application/json","my-custom-header":"Custom Value"},"cookies":["#), "{shown}");
}

#[test]
fn a_body_that_is_not_text_is_answered_in_base64() {
    let mut headers = Headers::new();
    headers.add(
        "content-type",
        SecretText::plain("application/octet-stream"),
    );
    headers.add("etag", SecretText::plain("\"1.0.20\""));
    let answer = Response::new(200, headers, vec![0xff, 0x00]);
    assert_eq!(
        written(&response(&answer).unwrap()),
        json!({
            "statusCode": 200,
            "headers": { "content-type": "application/octet-stream", "etag": "\"1.0.20\"" },
            "body": "/wA=",
            "isBase64Encoded": true,
        })
    );
}

#[test]
fn a_reply_asking_its_sender_to_wait_says_how_long() {
    let mut headers = Headers::new();
    headers.add("retry-after", SecretText::plain("30"));
    headers.add("Vary", SecretText::plain("accept"));
    headers.add("vary", SecretText::secret(Secret::new("cookie")));
    let answer = Response::new(503, headers, "");
    let text = response(&answer).unwrap();
    let json = written(&text);
    assert_eq!(json["statusCode"], json!(503));
    assert_eq!(json["headers"]["retry-after"], json!("30"));
    assert_eq!(json["headers"]["vary"], json!("accept,cookie"));
    assert_eq!(json["body"], json!(""));
    assert!(json.get("cookies").is_none());
    assert!(!text.to_string().contains("accept,cookie"));
    let mut dropped = Response::new(200, Headers::new(), "long");
    dropped.body = None;
    assert_eq!(written(&response(&dropped).unwrap())["body"], json!(""));
}

#[test]
fn a_status_lambda_does_not_answer_with_is_refused() {
    for status in [0, 99, 600, 999] {
        let answer = Response::new(status, Headers::new(), "");
        assert_eq!(response(&answer), Err(PayloadError::Status), "{status}");
    }
    for status in [100, 599] {
        assert!(response(&Response::new(status, Headers::new(), "")).is_ok());
    }
}

#[test]
fn each_error_has_its_kind_and_its_sentence() {
    for (error, kind, said) in [
        (
            PayloadError::Unreadable,
            "unreadable",
            "the event is not JSON",
        ),
        (
            PayloadError::TooLarge,
            "too_large",
            "the event is longer than is read",
        ),
        (
            PayloadError::TooDeep,
            "too_deep",
            "the event nests deeper than is read",
        ),
        (
            PayloadError::Repeated,
            "repeated",
            "the event names a member twice",
        ),
        (
            PayloadError::NotHttp,
            "not_http",
            "the event is no HTTP request of payload 2.0",
        ),
        (
            PayloadError::Malformed,
            "malformed",
            "the event is not written as Lambda writes a request",
        ),
        (
            PayloadError::Status,
            "bad_status",
            "a response's status is not from 100 to 599",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
        assert_eq!(error.said().id(), format!("aws.payload.{kind}"));
    }
}
