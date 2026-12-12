use lunarlight_http::Method;

use super::*;
use crate::sign::{PathForm, TokenPlace};

/// The keys of AWS's test suite, a part at a time, so that no line of
/// this file is a credential.
fn keys(token: Option<&str>) -> Credentials {
    let secret = ["wJalrXUtnFEMI", "K7MDENG+bPxRfiCYEXAMPLEKEY"].join("/");
    let credentials = Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new(secret));
    match token {
        Some(token) => credentials.with_session_token(Secret::new(token)),
        None => credentials,
    }
}

fn then() -> Timestamp {
    "2015-08-30T12:36:00Z".parse().unwrap()
}

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

/// The headers `signer` signs `request` with, each credential cut out as
/// a preview leaves it: the key's id, the token and the signature.
fn signed_and_emptied(
    signer: &Signer,
    request: &Request,
    token: Option<&str>,
) -> Vec<(String, String)> {
    let signature = signer.signature(request, then()).unwrap();
    let sent = signer.sign(request.clone(), then()).unwrap();
    sent.headers
        .iter()
        .map(|(name, value)| {
            let mut value = value.expose().replace("AKIDEXAMPLE", "");
            value = value.replace(signature.value().expose().as_str(), "");
            if let Some(token) = token {
                value = value.replace(token, "");
            }
            (name.clone(), value)
        })
        .collect()
}

#[test]
fn a_preview_is_the_signed_request_with_every_credential_left_empty() {
    let request = get("https://example.amazonaws.com/?Param2=value2&Param1=value1")
        .header("X-Note", SecretText::plain("kept"));
    for rules in [Rules::STANDARD, Rules::S3] {
        for (token, place) in [
            (None, TokenPlace::Signed),
            (Some("a-session-token"), TokenPlace::Signed),
            (Some("a-session-token"), TokenPlace::Added),
        ] {
            let rules = Rules {
                session: place,
                ..rules
            };
            let signer = Signer::new(keys(token), "us-east-1", "service")
                .unwrap()
                .with_rules(rules);
            let preview = signer.unkeyed().preview(&request, then()).unwrap();
            assert_eq!(
                preview.headers(),
                signed_and_emptied(&signer, &request, token),
                "{rules:?} {token:?}"
            );
            assert_eq!(preview.method(), Method::Get);
            assert_eq!(preview.url(), request.url.expose().as_str());
        }
    }
}

#[test]
fn a_preview_writes_the_form_of_each_header_a_signer_writes() {
    let unkeyed = Unkeyed::new("us-east-1", "service")
        .unwrap()
        .with_rules(Rules::S3)
        .with_session_token();
    let preview = unkeyed
        .preview(&get("https://example.amazonaws.com/"), then())
        .unwrap();
    let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    assert_eq!(
        preview.headers(),
        [
            ("X-Amz-Date".to_owned(), "20150830T123600Z".to_owned()),
            ("X-Amz-Content-Sha256".to_owned(), empty.to_owned()),
            ("X-Amz-Security-Token".to_owned(), String::new()),
            (
                "Authorization".to_owned(),
                "AWS4-HMAC-SHA256 Credential=/20150830/us-east-1/service/aws4_request, \
                 SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-security-token, \
                 Signature="
                    .to_owned()
            ),
        ]
    );
}

#[test]
fn a_presigned_preview_is_the_presigned_url_with_every_credential_left_empty() {
    let request = get("https://example.amazonaws.com/?Param1=value1");
    let presign = Presign::new(86_400).unwrap();
    for (token, place) in [
        (None, TokenPlace::Signed),
        (Some("a-session-token"), TokenPlace::Signed),
        (Some("a-session-token"), TokenPlace::Added),
    ] {
        let rules = Rules {
            session: place,
            ..Rules::STANDARD
        };
        let signer = Signer::new(keys(token), "us-east-1", "service")
            .unwrap()
            .with_rules(rules);
        let signature = signer
            .presigned_signature(&request, then(), presign)
            .unwrap();
        let presigned = signer.presign(request.clone(), then(), presign).unwrap();
        let mut url = presigned.url.expose().replace("AKIDEXAMPLE", "");
        url = url.replace(signature.value().expose().as_str(), "");
        if let Some(token) = token {
            url = url.replace(token, "");
        }
        let preview = signer
            .unkeyed()
            .presigned_preview(&request, then(), presign)
            .unwrap();
        assert_eq!(preview.url(), url, "{token:?} {place:?}");
        assert_eq!(preview.headers(), []);
    }
    let preview = Unkeyed::new("us-east-1", "service")
        .unwrap()
        .presigned_preview(&get("https://example.amazonaws.com/"), then(), presign)
        .unwrap();
    assert_eq!(
        preview.url(),
        "https://example.amazonaws.com/?X-Amz-Algorithm=AWS4-HMAC-SHA256\
         &X-Amz-Credential=%2F20150830%2Fus-east-1%2Fservice%2Faws4_request\
         &X-Amz-Date=20150830T123600Z&X-Amz-Expires=86400&X-Amz-SignedHeaders=host\
         &X-Amz-Signature="
    );
}

#[test]
fn a_secret_the_request_holds_is_written_empty_too() {
    let url = SecretText::plain("https://example.amazonaws.com/?Token=")
        .then_secret(Secret::new("t0ken"));
    let request = Request::new(Method::Get, url).header(
        "X-Note",
        SecretText::plain("a ").then_secret(Secret::new("hidden")),
    );
    let preview = Unkeyed::new("us-east-1", "service")
        .unwrap()
        .preview(&request, then())
        .unwrap();
    assert_eq!(preview.url(), "https://example.amazonaws.com/?Token=");
    assert_eq!(preview.headers()[0], ("X-Note".to_owned(), "a ".to_owned()));
    assert!(!format!("{preview:?}").contains("hidden"));
}

#[test]
fn an_unkeyed_signer_is_the_signer_without_its_keys() {
    let rules = Rules {
        path: PathForm::AsWritten,
        ..Rules::STANDARD
    };
    let signer = Signer::new(keys(Some("a-session-token")), "eu-west-1", "s3")
        .unwrap()
        .with_rules(rules);
    let unkeyed = signer.unkeyed();
    assert_eq!(
        unkeyed,
        Unkeyed::new("eu-west-1", "s3")
            .unwrap()
            .with_rules(rules)
            .with_session_token()
    );
    assert_eq!(
        (unkeyed.region(), unkeyed.service(), unkeyed.rules()),
        ("eu-west-1", "s3", rules)
    );
    assert!(unkeyed.has_session_token());
    let plain = Signer::new(keys(None), "eu-west-1", "s3")
        .unwrap()
        .unkeyed();
    assert!(!plain.has_session_token());
    assert_eq!(
        format!("{plain:?}"),
        format!(
            "Unkeyed {{ region: \"eu-west-1\", service: \"s3\", rules: {:?}, session_token: false }}",
            Rules::STANDARD
        )
    );
}

#[test]
fn a_preview_is_refused_what_the_request_is_and_a_signer_still_needs_a_key() {
    assert_eq!(Unkeyed::new("us east", "service"), Err(Error::Name));
    assert_eq!(Unkeyed::new("us-east-1", ""), Err(Error::Name));
    let unkeyed = Unkeyed::new("us-east-1", "service").unwrap();
    assert_eq!(
        unkeyed.preview(&get("ftp://example.com/"), then()),
        Err(Error::Url)
    );
    let presign = Presign::new(60).unwrap();
    assert_eq!(
        unkeyed.presigned_preview(&get("https://example.com/#top"), then(), presign),
        Err(Error::Url)
    );
    let empty = Credentials::new(Secret::new(""), Secret::new("key"));
    assert_eq!(
        Signer::new(empty, "us-east-1", "service"),
        Err(Error::Credentials)
    );
}
