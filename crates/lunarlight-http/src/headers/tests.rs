use super::*;
use crate::testing::a_credential;

fn read(headers: &Headers, name: &str) -> Option<String> {
    headers.get(name).map(|value| value.expose().to_string())
}

#[test]
fn a_header_is_found_however_its_name_is_spelled() {
    let headers = Headers::received([
        ("Content-Type", "application/json"),
        ("content-type", "text/xml"),
        ("X-Served-By", "edge"),
    ]);
    for name in ["content-type", "CONTENT-TYPE", "Content-Type"] {
        assert_eq!(read(&headers, name).as_deref(), Some("application/json"));
    }
    assert_eq!(read(&headers, "x-served-by").as_deref(), Some("edge"));
    let every: Vec<String> = headers
        .all("CONTENT-type")
        .map(|value| value.expose().to_string())
        .collect();
    assert_eq!(every, ["application/json", "text/xml"]);
}

#[test]
fn a_header_that_was_not_sent_is_absent_rather_than_empty() {
    // A lookup answering an empty value for a header that never arrived would
    // let a caller conclude the sender said something it did not.
    let headers = Headers::received([("Content-Length", "0"), ("X-Empty", "")]);
    assert_eq!(headers.get("content-type"), None);
    assert_eq!(headers.all("content-type").count(), 0);
    assert_eq!(read(&headers, "x-empty").as_deref(), Some(""));
    assert_eq!(Headers::new().get("content-type"), None);
    assert_eq!(Headers::new(), Headers::default());
}

#[test]
fn a_header_set_is_held_once_and_one_added_is_held_beside_the_others() {
    let mut headers = Headers::new();
    headers.add("accept", SecretText::plain("a"));
    headers.add("X-Kept", SecretText::plain("k"));
    headers.add("Accept", SecretText::plain("b"));
    assert_eq!(headers.to_string(), "accept: a\nX-Kept: k\nAccept: b");
    headers.set("ACCEPT", SecretText::plain("c"));
    assert_eq!(headers.to_string(), "X-Kept: k\nACCEPT: c");
}

#[test]
fn headers_are_read_in_the_order_they_were_sent() {
    let headers = Headers::received([("B", "1"), ("A", "2"), ("B", "3")]);
    let mut names = Vec::new();
    for (name, value) in &headers {
        names.push((name.as_str(), value.expose().to_string()));
    }
    let expected = [("B", "1"), ("A", "2"), ("B", "3")];
    assert_eq!(
        names,
        expected.map(|(name, value)| (name, value.to_owned()))
    );
}

#[test]
fn a_received_value_is_shown_only_where_its_header_carries_no_credential() {
    let credential = a_credential();
    let headers = Headers::received([
        ("Date", "Sun, 08 Nov 2026 22:00:00 GMT"),
        ("RETRY-AFTER", "7"),
        ("Set-Cookie", credential.as_str()),
        ("X-Named-By-Its-Sender", credential.as_str()),
    ]);
    assert_eq!(
        headers.to_string(),
        "Date: Sun, 08 Nov 2026 22:00:00 GMT\nRETRY-AFTER: 7\n\
         Set-Cookie: [REDACTED]\nX-Named-By-Its-Sender: [REDACTED]"
    );
    assert_eq!(
        format!("{headers:?}"),
        r#"{"Date": "Sun, 08 Nov 2026 22:00:00 GMT", "RETRY-AFTER": "7", "Set-Cookie": "[REDACTED]", "X-Named-By-Its-Sender": "[REDACTED]"}"#
    );
    assert_eq!(read(&headers, "set-cookie"), Some(credential));
}
