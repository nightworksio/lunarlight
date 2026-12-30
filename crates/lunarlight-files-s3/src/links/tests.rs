use std::time::Duration;

use lunarlight_testkit::StoppedClock;

use super::*;
use crate::tests::{bucket, keys};

/// 2026-12-26T12:01:00Z, a minute after the clock of these tests.
const EXPIRES: i64 = 1_798_286_460;

fn r2() -> Bucket {
    Bucket {
        name: "notes".to_owned(),
        region: "auto".to_owned(),
        endpoint: Some("https://0123456789abcdef.r2.cloudflarestorage.com".to_owned()),
    }
}

fn clock() -> StoppedClock {
    StoppedClock::at("2026-12-26T12:00:00Z".parse().unwrap())
}

fn s3() -> S3Links<StoppedClock> {
    S3Links::new(&bucket(), keys(), clock()).unwrap()
}

fn minute() -> Lifetime {
    Lifetime::new(Duration::from_secs(60)).unwrap()
}

fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// The form an upload is by.
fn form(upload: Result<SignedUpload, LinkError>) -> SignedForm {
    match upload.unwrap() {
        SignedUpload::Form(form) => form,
        SignedUpload::Link(link) => panic!("S3 holds a size by a form, not by {link:?}"),
    }
}

#[test]
fn a_read_is_a_get_presigned_for_as_long_as_it_holds() {
    let link = s3().read_link(&below("in/a b.png"), minute()).unwrap();
    assert_eq!((link.method(), link.expires()), (LinkMethod::Get, EXPIRES));
    assert_eq!(link.headers(), [] as [(&str, String); 0]);
    let url = link.url().expose();
    let signed = "https://s3.eu-west-1.amazonaws.com/notes/in/a%20b.png?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIDEXAMPLE%2F20261226%2Feu-west-1%2Fs3%2Faws4_request&X-Amz-Date=20261226T120000Z&X-Amz-Expires=60&X-Amz-SignedHeaders=host&X-Amz-Signature=";
    assert!(url.starts_with(signed), "{url}");
    assert_eq!(url.len(), signed.len() + 64);
}

#[test]
fn an_upload_of_any_size_is_a_put_that_signs_its_media_type() {
    for link in [
        s3().unbounded_upload(&below("kept"), "Image/PNG", minute()),
        R2Links::new(&r2(), keys(), clock())
            .unwrap()
            .unbounded_upload(&below("kept"), "Image/PNG", minute()),
    ] {
        let link = link.unwrap();
        assert_eq!((link.method(), link.expires()), (LinkMethod::Put, EXPIRES));
        assert_eq!(link.headers(), [("Content-Type", "image/png".to_owned())]);
        let url = link.url().expose();
        assert!(
            url.contains("&X-Amz-SignedHeaders=content-type%3Bhost&"),
            "{url}"
        );
    }
}

#[test]
fn an_upload_held_to_its_bounds_is_a_form_whose_policy_says_them() {
    let upload = Upload::new("image/png", 5);
    let made = form(s3().upload(&below("in/a.png"), &upload, minute()));
    assert_eq!(made.url(), "https://s3.eu-west-1.amazonaws.com/notes");
    assert_eq!((made.file(), made.expires()), ("file", EXPIRES));
    let named = |form: &SignedForm, name: &str| {
        let field = form.fields().iter().find(|(field, _)| *field == name);
        field.map(|(_, value)| value.expose().clone())
    };
    assert_eq!(named(&made, "key").as_deref(), Some("in/a.png"));
    assert_eq!(named(&made, "Content-Type").as_deref(), Some("image/png"));
    assert_eq!(named(&made, "x-amz-checksum-sha256"), None);
    // The last field is the signature of all before it.
    let (last, signature) = made.fields().last().unwrap();
    assert_eq!((*last, signature.expose().len()), ("x-amz-signature", 64));

    let held = form(s3().upload(&below("in/a.png"), &upload.sha256([0; 32]), minute()));
    let sum = named(&held, "x-amz-checksum-sha256");
    assert_eq!(
        sum.as_deref(),
        Some("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=")
    );
    assert_ne!(named(&held, "policy"), named(&made, "policy"));
}

#[test]
fn every_link_is_below_the_prefix_it_is_made_with() {
    let links = s3().within(below("users/7"));
    // A spelling of `..` is a name like any other, escaped as it stands.
    for (path, key) in [
        ("a.png", "a.png"),
        ("./a//b", "a/b"),
        ("%2e%2e/a", "%252e%252e/a"),
        ("a?b#c", "a%3Fb%23c"),
    ] {
        let link = links.read_link(&below(path), minute()).unwrap();
        let (url, _) = link.url().expose().split_once('?').unwrap();
        assert_eq!(
            url,
            format!("https://s3.eu-west-1.amazonaws.com/notes/users/7/{key}")
        );
    }
    assert!(Below::new("../8/a.png").is_err());
    let upload = Upload::new("image/png", 5);
    let made = form(links.upload(&below("a.png"), &upload, minute()));
    assert_eq!(made.fields()[0].1.expose(), "users/7/a.png");
    let kept = R2Links::new(&r2(), keys(), clock())
        .unwrap()
        .within(below("users/7"))
        .read_link(&below("a.png"), minute())
        .unwrap();
    let (url, _) = kept.url().expose().split_once('?').unwrap();
    assert_eq!(
        url,
        "https://0123456789abcdef.r2.cloudflarestorage.com/notes/users/7/a.png"
    );
}

#[test]
fn a_link_that_cannot_be_made_says_why() {
    let long = below(&"a".repeat(1025));
    let upload = Upload::new("image/png", 5);
    let reason = |error: Option<LinkError>| error.map(|error| error.reason());
    let read = s3().read_link(&long, minute());
    assert_eq!(reason(read.err()), Some(LinkErrorKind::Path));
    let filled = s3().upload(&below("${filename}"), &upload, minute());
    assert_eq!(reason(filled.err()), Some(LinkErrorKind::Path));
    let untyped = s3().upload(&below("a"), &Upload::new("png", 5), minute());
    assert_eq!(reason(untyped.err()), Some(LinkErrorKind::MediaType));
    let put = s3().unbounded_upload(&below("a"), "png", minute());
    assert_eq!(reason(put.err()), Some(LinkErrorKind::MediaType));

    let elsewhere = keys().only_to(["s3.eu-north-1.amazonaws.com"]).unwrap();
    let bound = S3Links::new(&bucket(), elsewhere, clock()).unwrap();
    let error = bound.read_link(&below("a"), minute()).unwrap_err();
    assert_eq!(error.reason(), LinkErrorKind::Refused);
    assert_ne!(error.detail(), "");
    let error = bound.upload(&below("a"), &upload, minute()).unwrap_err();
    assert_eq!(error.reason(), LinkErrorKind::Refused);
}

#[test]
fn a_bucket_of_r2_s_has_links_of_its_own() {
    let refused = S3Links::new(&r2(), keys(), clock()).unwrap_err();
    assert_eq!(refused.kind(), "unsupported");
    let nowhere = Bucket {
        endpoint: Some("ftp://x".to_owned()),
        ..bucket()
    };
    assert!(S3Links::new(&nowhere, keys(), clock()).is_err());
    assert!(R2Links::new(&nowhere, keys(), clock()).is_err());
    let unnamed = Bucket {
        name: "No".to_owned(),
        ..bucket()
    };
    assert!(R2Links::new(&unnamed, keys(), clock()).is_err());
}

#[test]
fn a_refusal_that_is_neither_the_path_s_nor_the_media_type_s_is_the_signer_s() {
    let error = s3::Bucket::new("No", &bucket().reached().unwrap()).unwrap_err();
    let refused = unmade(&error);
    assert_eq!(refused.reason(), LinkErrorKind::Refused);
    assert_eq!(refused.detail(), error.to_string());
}

#[test]
fn links_show_their_bucket_and_no_key() {
    assert_eq!(
        format!("{:?}", s3().within(below("in"))),
        r#"S3Links { bucket: "notes", region: "eu-west-1", within: Some("in"), .. }"#
    );
    let r2 = R2Links::new(&r2(), keys(), clock()).unwrap();
    assert_eq!(
        format!("{r2:?}"),
        r#"R2Links { bucket: "notes", region: "auto", within: None, .. }"#
    );
}
