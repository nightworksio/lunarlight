use lunarlight_http::Headers;
use serde_json::json;

use super::*;

fn answer(header: Option<&str>, body: &str) -> Response {
    let mut headers = Headers::new();
    if let Some(value) = header {
        headers.add("X-Amzn-ErrorType", SecretText::plain(value));
    }
    Response::new(400, headers, body)
}

fn named(header: Option<&str>, body: &str) -> Option<String> {
    error_name(&answer(header, body))
}

#[test]
fn a_request_is_a_post_to_the_root_with_its_action_and_its_parameters_sealed() {
    let endpoint = Endpoint::regional("dynamodb", "eu-west-1").unwrap();
    for (version, media_type) in [
        (JsonVersion::V1_0, "application/x-amz-json-1.0"),
        (JsonVersion::V1_1, "application/x-amz-json-1.1"),
    ] {
        assert_eq!(version.media_type(), media_type);
        let request = json_request(&endpoint, version, "DynamoDB_20120810.GetItem", "{}");
        assert_eq!(request.method, Method::Post);
        assert_eq!(
            request.url.expose().as_str(),
            "https://dynamodb.eu-west-1.amazonaws.com/"
        );
        let headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .collect();
        assert_eq!(
            headers,
            [
                ("Content-Type".to_owned(), media_type.to_owned()),
                (
                    "X-Amz-Target".to_owned(),
                    "DynamoDB_20120810.GetItem".to_owned()
                ),
            ]
        );
        assert_eq!(request.body, b"{}");
        assert!(request.sealed);
    }
}

#[test]
fn a_name_is_read_from_the_header_then_type_then_code() {
    let body = json!({ "__type": "aws#FromType", "code": "FromCode" }).to_string();
    assert_eq!(
        named(Some("FromHeader"), &body).as_deref(),
        Some("FromHeader")
    );
    assert_eq!(named(None, &body).as_deref(), Some("FromType"));
    let coded = json!({ "code": "FromCode" }).to_string();
    assert_eq!(named(None, &coded).as_deref(), Some("FromCode"));
    let typed_null = json!({ "__type": null, "code": "FromCode" }).to_string();
    assert_eq!(named(None, &typed_null).as_deref(), Some("FromCode"));
    let typed_number = json!({ "__type": 7, "code": "FromCode" }).to_string();
    assert_eq!(named(None, &typed_number).as_deref(), Some("FromCode"));
    assert_eq!(named(None, "{}"), None);
}

#[test]
fn a_header_that_names_nothing_is_not_passed_over_for_the_body() {
    let body = json!({ "__type": "FromType" }).to_string();
    assert_eq!(named(Some("a token"), &body), None);
    assert_eq!(named(Some(""), &body), None);
}

#[test]
fn a_name_is_cut_before_a_colon_and_after_a_hash() {
    let header = "ThrottlingException:http://internal.amazon.com/coral/com.amazon.coral.service/";
    assert_eq!(
        named(Some(header), "").as_deref(),
        Some("ThrottlingException")
    );
    let typed = json!({
        "__type": "com.amazonaws.dynamodb.v20120810#ResourceNotFoundException"
    });
    assert_eq!(
        named(None, &typed.to_string()).as_deref(),
        Some("ResourceNotFoundException")
    );
    let both = json!({ "__type": "aws#Shape:http://example.com/#fragment" });
    assert_eq!(named(None, &both.to_string()).as_deref(), Some("Shape"));
    assert_eq!(named(Some("a#b#Last"), "").as_deref(), Some("Last"));
}

#[test]
fn a_name_is_letters_and_digits_of_a_bounded_length() {
    let longest = "A".repeat(MOST_ERROR_NAME);
    assert_eq!(
        named(Some(longest.as_str()), "").as_deref(),
        Some(longest.as_str())
    );
    assert_eq!(
        named(Some("EC2ThrottledException"), "").as_deref(),
        Some("EC2ThrottledException")
    );
    let refused = [
        "",
        "x#",
        "#",
        ":x",
        "a token",
        "AWS.SimpleQueueService.NonExistentQueue",
        "Under_score",
        "Ünicode",
        "FQoGZXIvYXdzEJr+/=",
        &"A".repeat(MOST_ERROR_NAME + 1),
    ];
    for written in refused {
        assert_eq!(named(Some(written), ""), None, "{written}");
        let body = json!({ "__type": written }).to_string();
        assert_eq!(named(None, &body), None, "{written}");
    }
}

#[test]
fn a_body_that_is_no_object_within_bounds_names_nothing() {
    assert_eq!(named(None, ""), None);
    assert_eq!(named(None, "<html>ThrottlingException</html>"), None);
    assert_eq!(named(None, r#"["ThrottlingException"]"#), None);
    // A member named twice means two things to two readers.
    assert_eq!(named(None, r#"{"__type":"One","__type":"Two"}"#), None);
    let deepest = format!(
        r#"{{"__type":"Deep","x":{}1{}}}"#,
        "[".repeat(MOST_ERROR_DEPTH - 1),
        "]".repeat(MOST_ERROR_DEPTH - 1)
    );
    assert_eq!(named(None, &deepest).as_deref(), Some("Deep"));
    let deeper = format!(
        r#"{{"__type":"Deep","x":{}1{}}}"#,
        "[".repeat(MOST_ERROR_DEPTH),
        "]".repeat(MOST_ERROR_DEPTH)
    );
    assert_eq!(named(None, &deeper), None);
    let largest = format!(
        r#"{{"__type":"Large","x":"{}"}}"#,
        "x".repeat(MOST_ERROR_BYTES - 25)
    );
    assert_eq!(largest.len(), MOST_ERROR_BYTES);
    assert_eq!(named(None, &largest).as_deref(), Some("Large"));
    let larger = format!(
        r#"{{"__type":"Large","x":"{}"}}"#,
        "x".repeat(MOST_ERROR_BYTES - 24)
    );
    assert_eq!(named(None, &larger), None);
    let dropped = answer(None, r#"{"__type":"Dropped"}"#).within(1);
    assert_eq!(error_name(&dropped), None);
    let mut headed = answer(Some("Headed"), "").within(0);
    assert_eq!(error_name(&headed).as_deref(), Some("Headed"));
    headed.body = None;
    assert_eq!(error_name(&headed).as_deref(), Some("Headed"));
}

#[test]
fn the_throttled_names_pass_later_and_no_other_does() {
    for name in THROTTLED {
        assert!(throttled(name), "{name}");
        assert_eq!(named(Some(name), "").as_deref(), Some(name), "{name}");
    }
    for name in ["ResourceNotFoundException", "AccessDeniedException", ""] {
        assert!(!throttled(name), "{name}");
    }
}
