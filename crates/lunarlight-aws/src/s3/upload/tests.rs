use super::*;
use crate::s3::tests::bucket;
use crate::{Credentials, Endpoint, Rules};

fn keys() -> Credentials {
    Credentials::new(Secret::new("AKIDEXAMPLE"), Secret::new("key"))
}

fn signer(keys: Credentials) -> Signer {
    Signer::new(keys, "eu-west-1", crate::s3::SERVICE)
        .unwrap()
        .with_rules(Rules::S3)
}

fn noon() -> Timestamp {
    "2026-12-26T12:00:00.9Z".parse().unwrap()
}

fn minute() -> Presign {
    Presign::new(60).unwrap()
}

/// A form's fields, each value exposed.
fn exposed(form: &PostForm) -> Vec<(&'static str, String)> {
    form.fields()
        .iter()
        .map(|(name, value)| (*name, value.expose().to_string()))
        .collect()
}

/// The policy a form carries, as the JSON that is signed.
fn policy(form: &PostForm) -> String {
    let fields = exposed(form);
    let (_, policy) = fields.iter().find(|(name, _)| *name == "policy").unwrap();
    String::from_utf8(lunarlight_encoding::decode_base64(policy).unwrap()).unwrap()
}

#[test]
fn a_form_says_what_it_puts_and_its_policy_holds_every_field() {
    // The signature was worked out by a second implementation.
    let upload = bucket().upload("in/a.png", "image/png", 10).unwrap();
    let form = upload.form(&signer(keys()), noon(), minute()).unwrap();
    assert_eq!(form.url(), "https://s3.eu-west-1.amazonaws.com/notes");
    assert_eq!(
        policy(&form),
        r#"{"expiration":"2026-12-26T12:01:00.000Z","conditions":[{"bucket":"notes"},{"key":"in/a.png"},{"Content-Type":"image/png"},{"x-amz-algorithm":"AWS4-HMAC-SHA256"},{"x-amz-credential":"AKIDEXAMPLE/20261226/eu-west-1/s3/aws4_request"},{"x-amz-date":"20261226T120000Z"},["content-length-range",0,10]]}"#
    );
    let fields = exposed(&form);
    let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        [
            "key",
            "Content-Type",
            "x-amz-algorithm",
            "x-amz-credential",
            "x-amz-date",
            "policy",
            "x-amz-signature",
        ]
    );
    assert_eq!(
        fields.last().unwrap().1,
        "125fb137a7c819566217e91487a45945d8a0ab0514e9c8a492266d7974c690e1"
    );
    assert_eq!(FILE_FIELD, "file");
    let (url, parts) = form.clone().into_parts();
    assert_eq!(
        (url.as_str(), parts.as_slice()),
        (form.url(), form.fields())
    );
}

#[test]
fn a_checksum_and_a_session_token_are_held_as_well() {
    let upload = bucket().upload("in/a $1.png", "image/png", 10).unwrap();
    let upload = upload.sha256(*lunarlight_crypto::Digest::of("hello").as_bytes());
    let temporary = keys().with_session_token(Secret::new("token"));
    let form = upload.form(&signer(temporary), noon(), minute()).unwrap();
    let policy = policy(&form);
    for held in [
        r#"{"key":"in/a \u00241.png"}"#,
        r#"{"x-amz-checksum-algorithm":"SHA256"}"#,
        r#"{"x-amz-checksum-sha256":"LPJNul+wow4m6DsqxbninhsWHlwfp0JecwQzYpOLmCQ="}"#,
        r#"{"x-amz-security-token":"token"}"#,
    ] {
        assert!(policy.contains(held), "{held} in {policy}");
    }
    let fields = exposed(&form);
    assert_eq!(fields[0], ("key", "in/a $1.png".to_owned()));
    assert_eq!(
        fields.last().unwrap().1,
        "fad7b9e72301c85f656a3fd86964861e41d810e1d769f7c57731bbf987544d63"
    );
}

#[test]
fn a_form_shows_none_of_what_it_is_signed_with() {
    let upload = bucket().upload("kept", "image/png", 10).unwrap();
    let temporary = keys().with_session_token(Secret::new("the-token"));
    let form = upload.form(&signer(temporary), noon(), minute()).unwrap();
    let shown = format!("{form:?}");
    let fields = exposed(&form);
    let policy = &fields[fields.len() - 2];
    let signature = &fields[fields.len() - 1];
    assert_eq!((policy.0, signature.0), ("policy", "x-amz-signature"));
    for secret in ["AKIDEXAMPLE", "the-token", &policy.1, &signature.1] {
        assert!(!shown.contains(secret), "{shown}");
    }
}

#[test]
fn a_key_s3_would_change_and_a_media_type_that_is_none_are_refused() {
    let refused = |key: &str, media: &str| bucket().upload(key, media, 1).unwrap_err().reason();
    for key in ["", "a/../b", ".", "in/${filename}", "${"] {
        assert_eq!(refused(key, "image/png"), S3Kind::Key, "{key}");
    }
    for media in [
        "",
        "png",
        "image/png\r\nX: y",
        "text/plain; a=\"é\"",
        "text/plain; a=\"\t\"",
        "text/plain; a=\"${filename}\"",
    ] {
        assert_eq!(refused("kept", media), S3Kind::MediaType, "{media}");
    }
    let upload = bucket().upload("a{$b}", "Text/Plain;charset=\"a ~\"", 1);
    assert_eq!(upload.unwrap().media_type, "text/plain; charset=\"a ~\"");
}

#[test]
fn a_put_to_presign_signs_its_media_type() {
    let put = bucket().put_as("in/a.png", "Image/PNG").unwrap();
    assert_eq!((put.method, put.body.as_slice()), (Method::Put, &b""[..]));
    let signed = signer(keys())
        .presign(put, noon(), minute().unsigned_payload())
        .unwrap();
    let url = signed.url.expose().to_string();
    assert!(
        url.starts_with("https://s3.eu-west-1.amazonaws.com/notes/in/a.png?"),
        "{url}"
    );
    assert!(
        url.contains("X-Amz-SignedHeaders=content-type%3Bhost"),
        "{url}"
    );
    let sent = signed.headers.get("Content-Type").unwrap().expose();
    assert_eq!(sent.as_str(), "image/png");
    let refused = |key: &str, media: &str| bucket().put_as(key, media).unwrap_err().reason();
    assert_eq!(refused("..", "image/png"), S3Kind::Key);
    assert_eq!(refused("kept", "image/png\r\nX: y"), S3Kind::MediaType);
    assert_eq!(refused("kept", "png"), S3Kind::MediaType);
}

#[test]
fn a_form_is_signed_for_the_hosts_its_keys_are_bound_to_and_until_an_instant_there_is() {
    let upload = bucket().upload("kept", "image/png", 1).unwrap();
    let elsewhere = keys().only_to(["s3.eu-north-1.amazonaws.com"]).unwrap();
    assert_eq!(
        upload.form(&signer(elsewhere), noon(), minute()),
        Err(Error::Misdirected)
    );
    let here = keys().only_to(["s3.eu-west-1.amazonaws.com"]).unwrap();
    assert!(upload.form(&signer(here), noon(), minute()).is_ok());
    assert_eq!(
        upload.form(&signer(keys()), Timestamp::MAX, minute()),
        Err(Error::Expires)
    );
}

#[test]
fn a_policy_of_a_caller_s_own_is_signed_as_it_stands() {
    let endpoint = Endpoint::regional(crate::s3::SERVICE, "eu-west-1").unwrap();
    let url = endpoint.at("/notes");
    let signature = signer(keys()).policy(&url, "cG9saWN5", noon()).unwrap();
    assert_eq!(
        signature.expose(),
        "b33d63aa0393df3a301614876214af1313466e2bb2369ec1dec0d66cfdb649ce"
    );
    assert_eq!(signature.name(), Some("X-Amz-Signature"));
    let nowhere = signer(keys()).policy("notes", "cG9saWN5", noon());
    assert_eq!(nowhere, Err(Error::Url));
}
