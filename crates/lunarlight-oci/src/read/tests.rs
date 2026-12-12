use lunarlight_http::MediaReading;
use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::manifest::Artifact;
use crate::registry::{Limits, Registry};
use crate::testing::{driven, url};

const BASE: &str = "https://registry.example/v2/acme/app";

fn registry(limits: Limits) -> Registry {
    Registry::at("https://registry.example")
        .unwrap()
        .limits(limits)
}

fn session(limits: Limits) -> Session {
    Session::pull(&registry(limits), "acme/app").unwrap()
}

fn listing(tags: &[&str]) -> Vec<u8> {
    serde_json::json!({ "name": "acme/app", "tags": tags })
        .to_string()
        .into_bytes()
}

fn tag_names(tags: Option<Vec<Tag>>) -> Option<Vec<String>> {
    tags.map(|tags| tags.iter().map(ToString::to_string).collect())
}

#[test]
fn tags_are_paged_by_link_and_by_the_last_of_a_full_page() {
    let mut session = session(Limits::default().page(2));
    let (found, asked) = driven(
        session.tags(),
        vec![
            response(
                200,
                &[("Link", r#"</v2/acme/app/tags/list?n=2&last=b>; rel="next""#)],
                listing(&["a", "b"]),
            ),
            response(200, &[], listing(&["c", "d"])),
            response(200, &[], listing(&["e"])),
        ],
    );
    assert_eq!(
        tag_names(found.unwrap()).unwrap(),
        ["a", "b", "c", "d", "e"]
    );
    assert_eq!(
        asked,
        [
            format!("{BASE}/tags/list?n=2"),
            format!("{BASE}/tags/list?n=2&last=b"),
            format!("{BASE}/tags/list?n=2&last=d"),
        ]
    );
}

#[test]
fn a_listing_ends_at_an_empty_or_short_page_and_a_missing_repository_is_none() {
    let mut session = session(Limits::default().page(2));
    let (found, _) = driven(
        session.tags(),
        vec![response(200, &[], br#"{"tags":null}"#)],
    );
    assert_eq!(found, Ok(Some(Vec::new())));
    let (found, asked) = driven(
        session.tags(),
        vec![
            response(200, &[], listing(&["a", "b"])),
            response(
                200,
                &[("Link", r#"<?n=2&last=x>; rel="next""#)],
                listing(&[]),
            ),
        ],
    );
    assert_eq!(tag_names(found.unwrap()).unwrap(), ["a", "b"]);
    assert_eq!(asked.len(), 2);
    let (found, _) = driven(session.tags(), vec![response(404, &[], b"")]);
    assert_eq!(found, Ok(None));
    // A repository that is gone after its first page is no answer.
    let (found, _) = driven(
        session.tags(),
        vec![
            response(200, &[], listing(&["a", "b"])),
            response(404, &[], b""),
        ],
    );
    assert_eq!(found, Err(Kind::Answered));
    let link = format!(r#"<{BASE}/tags/list?n=2&last=a&sig=s>; rel="next""#);
    let (found, asked) = driven(
        session.tags(),
        vec![
            response(200, &[("Link", &link)], listing(&["a"])),
            response(200, &[], b"{}"),
        ],
    );
    assert_eq!(tag_names(found.unwrap()).unwrap(), ["a"]);
    assert_eq!(
        asked.last().unwrap(),
        &format!("{BASE}/tags/list?n=2&last=a&sig=s")
    );
}

#[test]
fn a_listing_led_to_a_signed_page_prints_no_signature() {
    let mut session = session(Limits::default().page(1));
    let mut tags = session.tags();
    tags.start();
    let link = format!(r#"<{BASE}/tags/list?n=1&last=a&sig=hunter2>; rel="next""#);
    let next = tags.answer(response(200, &[("Link", &link)], listing(&["a"])));
    assert!(matches!(next, Ok(Step::Send(_))));
    for shown in [format!("{tags:?}"), format!("{tags:#?}")] {
        assert!(shown.starts_with("Tags {"), "{shown}");
        assert!(shown.contains("first: false"), "{shown}");
        assert!(!shown.contains("hunter2"), "{shown}");
    }
}

#[test]
fn a_listing_that_cannot_be_read_is_refused() {
    let mut session = session(Limits::default().page(2).tags(3));
    let long = Response {
        body: None,
        ..response(200, &[], b"")
    };
    let elsewhere = r#"<https://elsewhere.example/v2/acme/app/tags/list?last=b>; rel="next""#;
    for (answers, kind) in [
        (vec![response(500, &[], b"")], Kind::Answered),
        (vec![long], Kind::TooLong),
        (vec![response(200, &[], b"[]")], Kind::Malformed),
        (vec![response(200, &[], listing(&["../x"]))], Kind::BadTag),
        (
            vec![response(200, &[], listing(&["a", "a"]))],
            Kind::Repeated,
        ),
        (
            vec![
                response(200, &[], listing(&["a", "b"])),
                response(200, &[], listing(&["b", "c"])),
            ],
            Kind::Repeated,
        ),
        (
            vec![
                response(200, &[], listing(&["a", "b"])),
                response(200, &[], listing(&["c", "d"])),
            ],
            Kind::TooMany,
        ),
        (
            vec![response(200, &[("Link", "nonsense")], listing(&["a"]))],
            Kind::BadLink,
        ),
        // A next page at no origin is at none that is the registry's.
        (
            vec![response(
                200,
                &[("Link", r#"<http://[>; rel="next""#)],
                listing(&["a"]),
            )],
            Kind::Elsewhere,
        ),
        (
            vec![response(200, &[("Link", elsewhere)], listing(&["a"]))],
            Kind::Elsewhere,
        ),
    ] {
        assert_eq!(driven(session.tags(), answers).0.map(|_| ()), Err(kind));
    }
}

const ALPINE_AMD64: &str = r#"{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a","size":2},"layers":[]}"#;

fn index_of(entries: &[(&str, &str, usize)]) -> String {
    let entries: Vec<String> = entries
        .iter()
        .map(|(platform, digest, size)| {
            let (os, architecture) = platform.split_once('/').unwrap();
            format!(
                r#"{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"{digest}","size":{size},"platform":{{"os":"{os}","architecture":"{architecture}"}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.index.v1+json","manifests":[{}]}}"#,
        entries.join(",")
    )
}

#[test]
fn a_manifest_s_digest_is_computed_over_its_bytes() {
    let mut session = session(Limits::default());
    let computed = Digest::sha256(ALPINE_AMD64.as_bytes());
    let claimed = [(
        "Docker-Content-Digest",
        "sha256:0000000000000000000000000000000000000000000000000000000000000000",
    )];
    let (found, asked) = driven(
        session.manifest("3.20").unwrap(),
        vec![response(200, &claimed, ALPINE_AMD64.as_bytes())],
    );
    let fetched = found.unwrap().unwrap();
    assert_eq!(fetched.digest(), &computed);
    assert_eq!(fetched.bytes(), ALPINE_AMD64.as_bytes());
    assert_eq!(fetched.manifest().form(), crate::Form::Image);
    assert_eq!(asked, [format!("{BASE}/manifests/3.20")]);

    let (found, asked) = driven(
        session.manifest(&computed.to_string()).unwrap(),
        vec![response(200, &[], ALPINE_AMD64.as_bytes())],
    );
    assert_eq!(found.unwrap().unwrap().digest(), &computed);
    assert_eq!(asked, [format!("{BASE}/manifests/{computed}")]);

    let (found, _) = driven(
        session.manifest(&computed.to_string()).unwrap(),
        vec![response(200, &[], b"{\"schemaVersion\":2}")],
    );
    assert_eq!(found, Err(Kind::WrongDigest));
    let (found, _) = driven(
        session.manifest("3.20").unwrap(),
        vec![response(404, &[], b"")],
    );
    assert_eq!(found, Ok(None));
    let (found, _) = driven(
        session.manifest("3.20").unwrap(),
        vec![response(200, &[], b"{}")],
    );
    assert_eq!(found, Err(Kind::Malformed));
    assert_eq!(session.manifest("a+b").unwrap_err().reason(), Kind::BadTag);
    let mut request = session.manifest("3.20").unwrap();
    let first = request.start();
    assert_eq!(header(&first, "accept").as_deref(), Some(media::ACCEPT));
    assert_eq!(first.most, crate::MOST_MANIFEST);
}

#[test]
fn the_answer_s_media_type_is_read_where_the_body_names_none() {
    let mut session = session(Limits::default());
    let body = index_of(&[(
        "linux/amd64",
        "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a",
        2,
    )])
    .replace(
        r#""mediaType":"application/vnd.oci.image.index.v1+json","#,
        "",
    );
    let (found, _) = driven(
        session.manifest("v1").unwrap(),
        vec![response(
            200,
            &[("Content-Type", media::DOCKER_LIST)],
            body.as_bytes(),
        )],
    );
    assert_eq!(
        found.unwrap().unwrap().manifest().media_type(),
        media::DOCKER_LIST
    );
}

#[test]
fn the_answer_s_media_type_is_read_as_the_registry_says_strictly_by_default() {
    let body = index_of(&[(
        "linux/amd64",
        "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a",
        2,
    )])
    .replace(
        r#""mediaType":"application/vnd.oci.image.index.v1+json","#,
        "",
    );
    let bare = format!("{}; charset", media::DOCKER_LIST);
    let answered = |registry: &Registry| {
        let mut session = Session::pull(registry, "acme/app").unwrap();
        let (found, _) = driven(
            session.manifest("v1").unwrap(),
            vec![response(200, &[("Content-Type", &bare)], body.as_bytes())],
        );
        found.unwrap().unwrap().manifest().media_type().to_owned()
    };
    let strict = registry(Limits::default());
    assert_eq!(strict.media_reading(), MediaReading::Strict);
    assert_eq!(answered(&strict), media::OCI_INDEX);
    let lenient = strict.media(MediaReading::Lenient);
    assert_eq!(answered(&lenient), media::DOCKER_LIST);
}

#[test]
fn an_image_of_a_platform_is_chosen_from_its_index_and_checked() {
    let mut session = session(Limits::default());
    let image = Digest::sha256(ALPINE_AMD64.as_bytes()).to_string();
    let size = ALPINE_AMD64.len();
    let index = index_of(&[("linux/arm64", &image, 1), ("linux/amd64", &image, size)]);
    let platform = Platform::parse("linux/x86_64").unwrap();
    let (found, asked) = driven(
        session.image("3.20", platform.clone()).unwrap(),
        vec![
            response(200, &[], index.as_bytes()),
            response(200, &[], ALPINE_AMD64.as_bytes()),
        ],
    );
    let resolved = found.unwrap().unwrap();
    assert_eq!(resolved.digest().to_string(), image);
    assert_eq!(
        resolved.index_digest(),
        Some(&Digest::sha256(index.as_bytes()))
    );
    assert_eq!(resolved.index().unwrap().manifests().len(), 2);
    assert_eq!(resolved.image().layers().len(), 0);
    assert_eq!(
        asked,
        [
            format!("{BASE}/manifests/3.20"),
            format!("{BASE}/manifests/{image}")
        ]
    );

    // A tag that names an image is that image.
    let (found, _) = driven(
        session.image("3.20", platform.clone()).unwrap(),
        vec![response(200, &[], ALPINE_AMD64.as_bytes())],
    );
    let resolved = found.unwrap().unwrap();
    assert_eq!(resolved.index(), None);
    assert_eq!(resolved.index_digest(), None);

    let (found, _) = driven(
        session.image("3.20", platform.clone()).unwrap(),
        vec![response(404, &[], b"")],
    );
    assert_eq!(found, Ok(None));
    let (found, _) = driven(
        session
            .image("3.20", Platform::parse("linux/s390x").unwrap())
            .unwrap(),
        vec![response(200, &[], index.as_bytes())],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::NoPlatform));

    let nested = index_of(&[(
        "linux/amd64",
        "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a",
        2,
    )]);
    let outer = index_of(&[(
        "linux/amd64",
        &Digest::sha256(nested.as_bytes()).to_string(),
        nested.len(),
    )]);
    let (found, _) = driven(
        session.image("3.20", platform.clone()).unwrap(),
        vec![
            response(200, &[], outer.as_bytes()),
            response(200, &[], nested.as_bytes()),
        ],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::WrongForm));

    let short = index_of(&[("linux/amd64", &image, 3)]);
    let (found, _) = driven(
        session.image("3.20", platform.clone()).unwrap(),
        vec![
            response(200, &[], short.as_bytes()),
            response(200, &[], b"{}{"),
        ],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::WrongDigest));
    let (found, _) = driven(
        session.image("3.20", platform).unwrap(),
        vec![
            response(200, &[], index.as_bytes()),
            response(200, &[], b"{}"),
        ],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::WrongSize));
    assert_eq!(
        session
            .image("", Platform::parse("linux/amd64").unwrap())
            .unwrap_err()
            .reason(),
        Kind::BadTag
    );
}

#[test]
fn a_blob_is_checked_by_its_digest_and_its_size() {
    let mut session = session(Limits::default().blob(16));
    let bytes = b"{}".to_vec();
    let config = Artifact::config();
    let digest = config.digest();
    let (found, asked) = driven(
        session.blob(digest, Some(2)).unwrap(),
        vec![response(200, &[], &bytes)],
    );
    assert_eq!(found, Ok(Some(bytes.clone())));
    assert_eq!(asked, [format!("{BASE}/blobs/{digest}")]);
    assert_eq!(session.blob(digest, Some(2)).unwrap().start().most, 2);
    assert_eq!(session.blob(digest, None).unwrap().start().most, 16);
    let (found, _) = driven(
        session.blob(digest, None).unwrap(),
        vec![response(200, &[], &bytes)],
    );
    assert_eq!(found, Ok(Some(bytes)));

    for (response, kind) in [
        (response(200, &[], b"{]"), Kind::WrongDigest),
        (response(200, &[], b"{}{}"), Kind::WrongSize),
        (response(500, &[], b""), Kind::Answered),
        (response(307, &[], b""), Kind::Redirected),
        (
            response(401, &[("WWW-Authenticate", "Bearer")], b""),
            Kind::BadChallenge,
        ),
    ] {
        assert_eq!(
            driven(session.blob(digest, Some(2)).unwrap(), vec![response]).0,
            Err(kind)
        );
    }
    let (found, _) = driven(
        session.blob(digest, Some(2)).unwrap(),
        vec![response(404, &[], b"")],
    );
    assert_eq!(found, Ok(None));
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull""#;
    let (found, asked) = driven(
        session.blob(digest, Some(2)).unwrap(),
        vec![
            response(401, &[("WWW-Authenticate", challenge)], b""),
            response(200, &[], br#"{"token":"p"}"#),
            response(200, &[], b"{}"),
        ],
    );
    assert_eq!(found, Ok(Some(b"{}".to_vec())));
    assert_eq!(asked.len(), 3);
    assert!(asked[1].starts_with("https://registry.example/token"));
    assert_eq!(asked[2], format!("{BASE}/blobs/{digest}"));
    assert_eq!(
        session.blob(digest, Some(17)).unwrap_err().reason(),
        Kind::TooLong
    );
    assert_eq!(
        session.blob(digest, Some(u64::MAX)).unwrap_err().reason(),
        Kind::TooLong
    );
}

#[test]
fn a_blob_redirected_where_the_client_would_not_follow_names_where() {
    let mut session = session(Limits::default());
    let digest = Artifact::config().digest().clone();
    for (location, origin) in [
        (
            "https://cdn.example/blob?sig=secret",
            Some("https://cdn.example"),
        ),
        ("/v2/elsewhere", Some("https://registry.example")),
        ("ftp://files.example/x", None),
    ] {
        for status in REDIRECTS {
            let mut flow = session.blob(&digest, None).unwrap();
            flow.start();
            let error = flow
                .answer(response(status, &[("Location", location)], b""))
                .unwrap_err();
            assert_eq!(error.reason(), Kind::Redirected);
            assert_eq!(error.origin(), origin);
            assert!(!error.to_string().contains("secret"));
        }
    }
}

#[test]
fn a_blob_is_asked_after_with_a_head_and_found_by_its_length() {
    let digest = Artifact::config().digest().clone();
    let named = digest.to_string();
    let mut session = session(Limits::default());
    let mut flow = session.exists(&digest);
    let asked = flow.start();
    assert_eq!(asked.method, Method::Head);
    assert_eq!(url(&asked), format!("{BASE}/blobs/{digest}"));
    let held = response(
        200,
        &[("Content-Length", " 2 "), ("Docker-Content-Digest", &named)],
        b"",
    );
    assert!(matches!(flow.answer(held), Ok(Step::Done(Some(2)))));

    // A storage service a blob is redirected to names no digest.
    let stored = response(200, &[("Content-Length", "2")], b"");
    let (found, _) = driven(session.exists(&digest), vec![stored]);
    assert_eq!(found, Ok(Some(2)));
    // One length, named more than once, is that length.
    for repeated in [
        response(200, &[("Content-Length", "2, 2")], b""),
        response(
            200,
            &[("Content-Length", "2"), ("Content-Length", "2")],
            b"",
        ),
    ] {
        let (found, _) = driven(session.exists(&digest), vec![repeated]);
        assert_eq!(found, Ok(Some(2)));
    }
    let (found, _) = driven(session.exists(&digest), vec![response(404, &[], b"")]);
    assert_eq!(found, Ok(None));
}

#[test]
fn a_blob_that_is_not_as_asked_or_has_no_length_is_refused() {
    let digest = Artifact::config().digest().clone();
    let mut session = session(Limits::default());
    let other = Digest::sha256(b"other").to_string();
    for (response, kind) in [
        (
            response(
                200,
                &[("Content-Length", "2"), ("Docker-Content-Digest", &other)],
                b"",
            ),
            Kind::WrongDigest,
        ),
        (response(200, &[], b""), Kind::Malformed),
        (
            response(200, &[("Content-Length", "")], b""),
            Kind::Malformed,
        ),
        (
            response(200, &[("Content-Length", "-2")], b""),
            Kind::Malformed,
        ),
        (
            response(200, &[("Content-Length", "+2")], b""),
            Kind::Malformed,
        ),
        (
            response(200, &[("Content-Length", "99999999999999999999")], b""),
            Kind::Malformed,
        ),
        (
            response(200, &[("Content-Length", "2, 3")], b""),
            Kind::Malformed,
        ),
        // The length of a body that a client decodes is not the blob's.
        (
            response(
                200,
                &[("Content-Length", "2"), ("Content-Encoding", "gzip")],
                b"",
            ),
            Kind::Malformed,
        ),
        (response(500, &[], b""), Kind::Answered),
        (
            response(307, &[("Location", "https://elsewhere.example/b")], b""),
            Kind::Redirected,
        ),
    ] {
        let (found, _) = driven(session.exists(&digest), vec![response]);
        assert_eq!(found, Err(kind));
    }
    let mut flow = session.exists(&digest);
    flow.start();
    let error = flow
        .answer(response(
            302,
            &[("Location", "https://elsewhere.example/b?sig=s")],
            b"",
        ))
        .unwrap_err();
    assert_eq!(error.origin(), Some("https://elsewhere.example"));
}
