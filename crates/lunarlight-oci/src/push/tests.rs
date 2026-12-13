use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::manifest::Artifact;
use crate::registry::Registry;
use crate::testing::sent;

const BASE: &str = "https://registry.example/v2/acme/app";

/// An answer of `status` with `headers` and no body.
fn answer(status: u16, headers: &[(&str, &str)]) -> Response {
    response(status, headers, "")
}

fn session() -> Session {
    Session::push(
        &Registry::at("https://registry.example").unwrap(),
        "acme/app",
    )
    .unwrap()
}

#[test]
fn a_blob_is_uploaded_whole_under_its_digest() {
    let mut session = session();
    let mut flow = session.upload("application/vnd.example.notes.v1+gzip", b"notes".to_vec());
    let begun = flow.start();
    assert_eq!(begun.method, Method::Post);
    assert_eq!(
        begun.url.expose().as_str(),
        format!("{BASE}/blobs/uploads/")
    );
    assert_eq!(begun.body, b"");

    let digest = Digest::sha256(b"notes");
    let put = sent(
        flow.answer(answer(
            202,
            &[("Location", "/v2/acme/app/blobs/uploads/u1?_state=s3cr3t")],
        ))
        .unwrap(),
    );
    assert_eq!(put.method, Method::Put);
    assert_eq!(
        put.url.expose().as_str(),
        format!(
            "https://registry.example/v2/acme/app/blobs/uploads/u1?_state=s3cr3t&digest={}",
            digest.to_string().replace(':', "%3A")
        )
    );
    assert!(!put.url.redacted().contains("s3cr3t"));
    assert_eq!(put.body, b"notes");
    assert_eq!(
        header(&put, "content-type").as_deref(),
        Some(media::OCTET_STREAM)
    );

    let Step::Done(descriptor) = flow.answer(answer(201, &[])).unwrap() else {
        panic!("not done");
    };
    assert_eq!(descriptor.digest(), &digest);
    assert_eq!(descriptor.size(), 5);
    assert_eq!(
        descriptor.media_type(),
        "application/vnd.example.notes.v1+gzip"
    );
}

#[test]
fn an_upload_that_leads_elsewhere_or_nowhere_is_refused() {
    let mut session = session();
    for (begun, kind, origin) in [
        (answer(202, &[]), Kind::NoLocation, None),
        (
            answer(202, &[("Location", "http://[")]),
            Kind::NoLocation,
            None,
        ),
        (
            answer(202, &[("Location", "https://storage.example/u1?sig=x")]),
            Kind::Elsewhere,
            Some("https://storage.example"),
        ),
        (
            answer(202, &[("Location", "ftp://storage.example/u1")]),
            Kind::Elsewhere,
            None,
        ),
        (answer(405, &[]), Kind::Answered, None),
    ] {
        let mut flow = session.upload("t", b"x".to_vec());
        flow.start();
        let error = flow.answer(begun).unwrap_err();
        assert_eq!((error.reason(), error.origin()), (kind, origin));
    }
    let mut flow = session.upload("t", b"x".to_vec());
    flow.start();
    sent(
        flow.answer(answer(202, &[("Location", "https://registry.example/u")]))
            .unwrap(),
    );
    assert_eq!(
        flow.answer(answer(400, &[])).unwrap_err().status(),
        Some(400)
    );
}

#[test]
fn an_upload_challenged_asks_for_a_token_that_may_push() {
    let mut session = session();
    let mut flow = session.upload("t", b"x".to_vec());
    flow.start();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull,push""#;
    let token = sent(
        flow.answer(answer(401, &[("WWW-Authenticate", challenge)]))
            .unwrap(),
    );
    assert!(
        token
            .url
            .expose()
            .ends_with("scope=repository%3Aacme%2Fapp%3Apull%2Cpush")
    );
    let again = response(200, &[], r#"{"token":"p"}"#);
    let begun = sent(flow.answer(again).unwrap());
    assert_eq!(begun.method, Method::Post);
    assert_eq!(header(&begun, "authorization").as_deref(), Some("Bearer p"));
    let put = sent(flow.answer(answer(202, &[("Location", "/u")])).unwrap());
    assert_eq!(header(&put, "authorization").as_deref(), Some("Bearer p"));
}

#[test]
fn a_manifest_put_challenged_asks_for_a_token_and_puts_it_again() {
    let mut session = session();
    let manifest = Artifact::new("application/vnd.example.notes.v1").manifest();
    let mut flow = session
        .put("v1", media::OCI_MANIFEST, manifest.clone())
        .unwrap();
    flow.start();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull,push""#;
    let token = sent(
        flow.answer(answer(401, &[("WWW-Authenticate", challenge)]))
            .unwrap(),
    );
    assert!(
        token
            .url
            .expose()
            .starts_with("https://registry.example/token")
    );
    let again = response(200, &[], r#"{"token":"p"}"#);
    let put = sent(flow.answer(again).unwrap());
    assert_eq!(put.method, Method::Put);
    assert_eq!(header(&put, "authorization").as_deref(), Some("Bearer p"));
    assert_eq!(put.body, manifest);
}

#[test]
fn a_manifest_is_put_under_a_tag_or_its_digest() {
    let mut session = session();
    let manifest = Artifact::new("application/vnd.example.notes.v1").manifest();
    let digest = Digest::sha256(&manifest);
    let mut flow = session
        .put("v1", media::OCI_MANIFEST, manifest.clone())
        .unwrap();
    let put = flow.start();
    assert_eq!(put.method, Method::Put);
    assert_eq!(put.url.expose().as_str(), format!("{BASE}/manifests/v1"));
    assert_eq!(
        header(&put, "content-type").as_deref(),
        Some(media::OCI_MANIFEST)
    );
    assert_eq!(put.body, manifest);
    let Step::Done(found) = flow.answer(answer(201, &[])).unwrap() else {
        panic!("not done");
    };
    assert_eq!(found, digest);

    let mut flow = session
        .put(&digest.to_string(), media::OCI_MANIFEST, manifest.clone())
        .unwrap();
    assert_eq!(
        flow.start().url.expose().as_str(),
        format!("{BASE}/manifests/{digest}")
    );
    assert_eq!(
        flow.answer(answer(400, &[])).unwrap_err().reason(),
        Kind::Answered
    );
    let mut flow = session
        .put("v1", media::OCI_MANIFEST, manifest.clone())
        .unwrap();
    flow.start();
    let challenge = answer(401, &[("WWW-Authenticate", "Bearer")]);
    assert_eq!(
        flow.answer(challenge).unwrap_err().reason(),
        Kind::BadChallenge
    );

    let other = Digest::sha256(b"other").to_string();
    assert_eq!(
        session
            .put(&other, media::OCI_MANIFEST, manifest.clone())
            .unwrap_err()
            .reason(),
        Kind::WrongDigest
    );
    assert_eq!(
        session
            .put("-x", media::OCI_MANIFEST, manifest)
            .unwrap_err()
            .reason(),
        Kind::BadTag
    );
}

#[test]
fn a_blob_is_mounted_from_another_repository_or_left_to_be_uploaded() {
    let digest = Digest::sha256(b"notes");
    let mut session = session();
    let mut flow = session.mount(&digest, "acme/base").unwrap();
    let asked = flow.start();
    assert_eq!(asked.method, Method::Post);
    assert_eq!(
        asked.url.expose().as_str(),
        format!("{BASE}/blobs/uploads/?mount={digest}&from=acme/base")
    );
    assert_eq!(asked.body, b"");
    let mounted = answer(201, &[("Location", "/v2/acme/app/blobs/sha256:x")]);
    assert!(matches!(flow.answer(mounted), Ok(Step::Done(true))));

    let mut flow = session.mount(&digest, "acme/base").unwrap();
    flow.start();
    let begun = answer(202, &[("Location", "/v2/acme/app/blobs/uploads/two")]);
    assert!(matches!(flow.answer(begun), Ok(Step::Done(false))));

    let mut flow = session.mount(&digest, "acme/base").unwrap();
    flow.start();
    let refused = flow.answer(answer(404, &[])).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Answered, Some(404))
    );
}

#[test]
fn a_mount_is_only_from_a_repository_written_as_a_registry_names_one() {
    let digest = Digest::sha256(b"notes");
    let mut session = session();
    for from in ["", "Acme/base", "acme//base", "../x", "a?b"] {
        assert_eq!(
            session
                .mount(&digest, from)
                .map(|_| ())
                .map_err(|e| e.reason()),
            Err(Kind::BadRepository),
            "{from}"
        );
    }
    assert_eq!(session.scope(), "repository:acme/app:pull,push");
}

#[test]
fn a_mount_given_the_bytes_carries_on_with_the_upload_begun_instead() {
    let bytes = b"notes".to_vec();
    let digest = Digest::sha256(&bytes);
    let mut session = session();
    let mut flow = session
        .mount(&digest, "acme/base")
        .unwrap()
        .or_upload("t", bytes.clone())
        .unwrap();
    let asked = flow.start();
    assert_eq!(asked.method, Method::Post);
    assert_eq!(
        asked.url.expose().as_str(),
        format!("{BASE}/blobs/uploads/?mount={digest}&from=acme/base")
    );
    assert_eq!(asked.body, b"");
    let begun = answer(
        202,
        &[("Location", "/v2/acme/app/blobs/uploads/u2?_state=s3cr3t")],
    );
    let put = sent(flow.answer(begun).unwrap());
    assert_eq!(put.method, Method::Put);
    assert_eq!(
        put.url.expose().as_str(),
        format!(
            "https://registry.example/v2/acme/app/blobs/uploads/u2?_state=s3cr3t&digest={}",
            digest.to_string().replace(':', "%3A")
        )
    );
    assert!(!put.url.redacted().contains("s3cr3t"));
    assert_eq!(put.body, bytes);
    assert_eq!(
        header(&put, "content-type").as_deref(),
        Some(media::OCTET_STREAM)
    );
    let Step::Done(pushed) = flow.answer(answer(201, &[])).unwrap() else {
        panic!("not done");
    };
    assert!(!pushed.mounted());
    assert_eq!(pushed, Pushed::Uploaded(Descriptor::of("t", &bytes)));
    assert_eq!(Descriptor::from(pushed), Descriptor::of("t", &bytes));

    let mut flow = session
        .mount(&digest, "acme/base")
        .unwrap()
        .or_upload("t", bytes.clone())
        .unwrap();
    flow.start();
    let Step::Done(pushed) = flow.answer(answer(201, &[])).unwrap() else {
        panic!("not done");
    };
    assert!(pushed.mounted());
    assert_eq!(pushed.descriptor(), &Descriptor::of("t", &bytes));
    assert_eq!(Descriptor::from(pushed), Descriptor::of("t", &bytes));
}

#[test]
fn a_mount_carried_on_is_held_as_an_upload_is() {
    let bytes = b"x".to_vec();
    let digest = Digest::sha256(&bytes);
    let mut session = session();
    for (begun, kind, origin) in [
        (answer(202, &[]), Kind::NoLocation, None),
        (
            answer(202, &[("Location", "http://[")]),
            Kind::NoLocation,
            None,
        ),
        (
            answer(202, &[("Location", "https://storage.example/u1?sig=x")]),
            Kind::Elsewhere,
            Some("https://storage.example"),
        ),
        (answer(404, &[]), Kind::Answered, None),
    ] {
        let mut flow = session
            .mount(&digest, "acme/base")
            .unwrap()
            .or_upload("t", bytes.clone())
            .unwrap();
        flow.start();
        let error = flow.answer(begun).unwrap_err();
        assert_eq!((error.reason(), error.origin()), (kind, origin));
    }
    let mut flow = session
        .mount(&digest, "acme/base")
        .unwrap()
        .or_upload("t", bytes.clone())
        .unwrap();
    flow.start();
    sent(
        flow.answer(answer(202, &[("Location", "https://registry.example/u")]))
            .unwrap(),
    );
    assert_eq!(
        flow.answer(answer(400, &[])).unwrap_err().status(),
        Some(400)
    );
}

#[test]
fn a_mount_is_carried_on_only_with_the_bytes_it_names() {
    let mut session = session();
    let digest = Digest::sha256(b"notes");
    let wrong = session
        .mount(&digest, "acme/base")
        .unwrap()
        .or_upload("t", b"other".to_vec())
        .map(|_| ())
        .unwrap_err();
    assert_eq!(wrong.reason(), Kind::WrongDigest);

    // A blob mounted by a digest of another algorithm keeps it.
    let sha512 = Digest::parse(concat!(
        "sha512:9b71d224bd62f3785d96d46ad3ea3d73319bfbc2890caadae2dff72519673ca7",
        "2323c3d99ba5c11d7c7acc6e14b8c5da0c4663475c2e5c3adef46f73bcdec043"
    ))
    .unwrap();
    let mut flow = session
        .mount(&sha512, "acme/base")
        .unwrap()
        .or_upload("t", b"hello".to_vec())
        .unwrap();
    flow.start();
    let put = sent(flow.answer(answer(202, &[("Location", "/u")])).unwrap());
    assert_eq!(
        put.url.expose().as_str(),
        format!(
            "https://registry.example/u?digest={}",
            sha512.to_string().replace(':', "%3A")
        )
    );
    let Step::Done(pushed) = flow.answer(answer(201, &[])).unwrap() else {
        panic!("not done");
    };
    assert_eq!(pushed.descriptor().digest(), &sha512);
    assert_eq!(pushed.descriptor().size(), 5);
    assert_eq!(pushed.descriptor().media_type(), "t");
}

#[test]
fn an_upload_under_a_path_is_put_where_its_origin_says() {
    let under = Registry::under("https://proxy.example/registry").unwrap();
    let mut session = Session::push(&under, "acme/app").unwrap();
    let mut flow = session.upload("application/octet-stream", b"notes".to_vec());
    assert_eq!(
        flow.start().url.expose().as_str(),
        "https://proxy.example/registry/v2/acme/app/blobs/uploads/"
    );
    let put = sent(
        flow.answer(answer(202, &[("Location", "/uploads/u1?_state=s3cr3t")]))
            .unwrap(),
    );
    let digest = Digest::sha256(b"notes");
    assert_eq!(
        put.url.expose().as_str(),
        format!(
            "https://proxy.example/uploads/u1?_state=s3cr3t&digest={}",
            digest.to_string().replace(':', "%3A")
        )
    );
    assert_eq!(
        put.url.redacted(),
        "https://proxy.example[REDACTED:a URL the registry led to]"
    );
    let mut elsewhere = session.upload("application/octet-stream", b"notes".to_vec());
    elsewhere.start();
    let refused = elsewhere
        .answer(answer(
            202,
            &[("Location", "https://other.example/registry/uploads/u1")],
        ))
        .unwrap_err();
    assert_eq!(
        (refused.reason(), refused.origin()),
        (Kind::Elsewhere, Some("https://other.example"))
    );
}
