use lunarlight_http::MediaReading;
use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::manifest::Artifact;
use crate::registry::{EntryReading, Limits, PageBy, Registry};
use crate::testing::{driven, sent, url};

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

fn tag_names(tags: Option<Listing<Tag>>) -> Option<Vec<String>> {
    tags.map(|tags| tags.entries().iter().map(ToString::to_string).collect())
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
    assert_eq!(tag_names(found.unwrap()), Some(Vec::new()));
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
    assert_eq!(found.map(tag_names), Ok(None));
    // A repository that is gone after its first page is no answer.
    let (found, _) = driven(
        session.tags(),
        vec![
            response(200, &[], listing(&["a", "b"])),
            response(404, &[], b""),
        ],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::Answered));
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
fn a_listing_keeps_its_first_page_s_date_and_names_where_its_link_led() {
    let mut session = session(Limits::default().page(1));
    let mut tags = session.tags();
    tags.start();
    let link = format!(r#"<{BASE}/tags/list?n=1&last=a&sig=hunter2>; rel="next""#);
    let first = response(
        200,
        &[("Link", &link), ("Date", "Sun, 06 Nov 1994 08:49:37 GMT")],
        listing(&["a"]),
    );
    let next = sent(tags.answer(first).unwrap());
    assert_eq!(
        next.url.redacted(),
        "https://registry.example[REDACTED:a URL the registry led to]"
    );
    let last = response(200, &[("Date", "Mon, 07 Nov 1994 08:49:37 GMT")], b"{}");
    let Ok(Step::Done(Some(read))) = tags.answer(last) else {
        panic!("the listing is read");
    };
    assert_eq!(read.date(), Some("1994-11-06T08:49:37Z".parse().unwrap()));
    assert!(!read.more());
    assert_eq!(read.clone().into_entries().len(), 1);
    let (found, _) = driven(session.tags(), vec![response(200, &[], listing(&[]))]);
    assert_eq!(found.unwrap().unwrap().date(), None);
}

#[test]
fn a_listing_paged_by_last_alone_reads_a_link_as_saying_there_is_more() {
    let registry = registry(Limits::default().page(2)).page_by(PageBy::Last);
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    let elsewhere = r#"<https://elsewhere.example/v2/acme/app/tags/list?last=b>; rel="next""#;
    let (found, asked) = driven(
        session.tags(),
        vec![
            // A Link names a next page, wherever, so the page after is asked
            // for by its last tag, at the registry.
            response(200, &[("Link", elsewhere)], listing(&["a"])),
            // A Link that cannot be read is passed over, and a full page
            // pages on.
            response(200, &[("Link", "nonsense")], listing(&["b", "c"])),
            response(
                200,
                &[("Link", r#"</v2/acme/app/tags/list?n=2&last=x>; rel="next""#)],
                listing(&["d"]),
            ),
            // A short page with a Link that cannot be read ends it.
            response(200, &[("Link", "nonsense")], listing(&["e"])),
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
            format!("{BASE}/tags/list?n=2&last=a"),
            format!("{BASE}/tags/list?n=2&last=c"),
            format!("{BASE}/tags/list?n=2&last=d"),
        ]
    );
    // A short page with no Link ends it, and so does an empty one.
    let (found, asked) = driven(session.tags(), vec![response(200, &[], listing(&["a"]))]);
    assert_eq!(tag_names(found.unwrap()).unwrap(), ["a"]);
    assert_eq!(asked.len(), 1);
    let (found, asked) = driven(
        session.tags(),
        vec![
            response(200, &[], listing(&["a", "b"])),
            response(200, &[("Link", elsewhere)], listing(&[])),
        ],
    );
    assert_eq!(tag_names(found.unwrap()).unwrap(), ["a", "b"]);
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_listing_s_first_page_is_read_alone_with_the_number_asked() {
    let mut session = session(Limits::default().page(2));
    let link = r#"</v2/acme/app/tags/list?n=3&last=c>; rel="next""#;
    for (page, more) in [
        (response(200, &[], listing(&["a", "b", "c"])), true),
        (response(200, &[("Link", link)], listing(&["a"])), true),
        (response(200, &[], listing(&["a", "b"])), false),
        (response(200, &[], listing(&[])), false),
    ] {
        let (found, asked) = driven(session.tags().first_page(3), vec![page]);
        assert_eq!(found.unwrap().unwrap().more(), more);
        assert_eq!(asked, [format!("{BASE}/tags/list?n=3")]);
    }
    let (found, asked) = driven(
        session.tags().first_page(0),
        vec![response(200, &[], listing(&["a"]))],
    );
    assert!(found.unwrap().unwrap().more());
    assert_eq!(asked, [format!("{BASE}/tags/list?n=1")]);
    let (found, _) = driven(session.tags().first_page(3), vec![response(404, &[], b"")]);
    assert_eq!(found.map(tag_names), Ok(None));
    // Read alone, a Link is still read as the registry pages it.
    let (found, _) = driven(
        session.tags().first_page(3),
        vec![response(200, &[("Link", "nonsense")], listing(&["a"]))],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::BadLink));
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
fn a_body_longer_than_was_read_names_the_limit_that_held() {
    let cut = response(200, &[], b"{}").within(1);
    let refused = read_body(&cut).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(1)));
    assert_eq!(Error::new(Kind::TooLong).most(), None);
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
    assert_eq!(fetched.date(), None);
    assert_eq!(fetched.manifest().form(), crate::Form::Image);
    assert_eq!(asked, [format!("{BASE}/manifests/3.20")]);

    let (found, asked) = driven(
        session.manifest(&computed.to_string()).unwrap(),
        vec![response(200, &[], ALPINE_AMD64.as_bytes())],
    );
    assert_eq!(found.unwrap().unwrap().digest(), &computed);
    assert_eq!(asked, [format!("{BASE}/manifests/{computed}")]);
    let dated = [("Date", "Sun, 06 Nov 1994 08:49:37 GMT")];
    let (found, _) = driven(
        session.manifest("3.20").unwrap(),
        vec![response(200, &dated, ALPINE_AMD64.as_bytes())],
    );
    assert_eq!(
        found.unwrap().unwrap().date(),
        Some("1994-11-06T08:49:37Z".parse().unwrap())
    );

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
    assert_eq!(first.most, Some(crate::MOST_MANIFEST));
    // A bound lifted past the specification's is the one asked.
    let lifted = registry(Limits::default().manifest(16 << 20).manifest_cap_lifted());
    let mut lifted = Session::pull(&lifted, "acme/app").unwrap();
    assert_eq!(
        lifted.manifest("3.20").unwrap().start().most,
        Some(16 << 20)
    );
}

#[test]
fn a_page_of_a_listing_is_read_within_its_bound() {
    let mut session = session(Limits::default().page_bytes(64));
    assert_eq!(session.tags().start().most, Some(64));
    assert_eq!(
        registry(Limits::default().page_bytes(65))
            .catalog()
            .start()
            .most,
        Some(65)
    );
    let subject = Artifact::config().digest().clone();
    assert_eq!(session.referrers(&subject, None).start().most, Some(64));
    assert_eq!(
        Session::pull(&registry(Limits::default()), "acme/app")
            .unwrap()
            .tags()
            .start()
            .most,
        Some(crate::MOST_PAGE_BYTES)
    );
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
fn an_index_read_leniently_resolves_past_an_entry_that_is_no_descriptor() {
    let lenient = registry(Limits::default()).entries(EntryReading::Lenient);
    let mut session = Session::pull(&lenient, "acme/app").unwrap();
    let image = Digest::sha256(ALPINE_AMD64.as_bytes()).to_string();
    let size = ALPINE_AMD64.len();
    let index = format!(
        r#"{{"manifests":[{{"digest":"md5:d41d8cd98f00b204e9800998ecf8427e","platform":{{"os":"linux","architecture":"arm64"}}}},{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"{image}","size":{size},"platform":{{"os":"linux","architecture":"amd64"}}}}]}}"#
    );
    let (found, _) = driven(
        session
            .image("3.20", Platform::parse("linux/amd64").unwrap())
            .unwrap(),
        vec![
            response(200, &[], index.as_bytes()),
            response(200, &[], ALPINE_AMD64.as_bytes()),
        ],
    );
    let resolved = found.unwrap().unwrap();
    assert_eq!(resolved.digest().to_string(), image);
    assert_eq!(resolved.index().unwrap().manifests().len(), 1);
    // The entry chosen is read strictly, its digest first.
    let (found, _) = driven(
        session
            .image("3.20", Platform::parse("linux/arm64").unwrap())
            .unwrap(),
        vec![response(200, &[], index.as_bytes())],
    );
    assert_eq!(found.map(|_| ()), Err(Kind::UnsupportedAlgorithm));
    // Read strictly, the index is refused.
    let mut strict = Session::pull(&registry(Limits::default()), "acme/app").unwrap();
    let (found, _) = driven(
        strict.manifest("3.20").unwrap(),
        vec![response(200, &[], index.as_bytes())],
    );
    assert_eq!(found, Err(Kind::Malformed));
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
    assert_eq!(session.blob(digest, Some(2)).unwrap().start().most, Some(2));
    assert_eq!(session.blob(digest, None).unwrap().start().most, Some(16));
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
    let mut session = Session::pull(
        &registry(Limits::default())
            .redirecting(["https://blobs.example"])
            .unwrap(),
        "acme/app",
    )
    .unwrap();
    let digest = Artifact::config().digest().clone();
    for (location, origin) in [
        (
            "https://cdn.example/blob?sig=secret",
            Some("https://cdn.example"),
        ),
        (
            "http://registry.example/v2/acme",
            Some("http://registry.example"),
        ),
        ("http://blobs.example/x", Some("http://blobs.example")),
        ("ftp://files.example/x", None),
        // A login is sent on as a credential, so a URL with one is at none.
        ("https://user@blobs.example/x", None),
        ("https://:pw@registry.example/v2/acme", None),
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
fn a_blob_redirected_is_followed_to_the_registry_with_its_credential_and_to_storage_without() {
    let mut session = stored();
    let digest = Artifact::config().digest().clone();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example""#;
    let mut flow = session.blob(&digest, Some(2)).unwrap();
    flow.start();
    sent(
        flow.answer(response(401, &[("WWW-Authenticate", challenge)], b""))
            .unwrap(),
    );
    let again = sent(
        flow.answer(response(200, &[], br#"{"token":"t0k"}"#))
            .unwrap(),
    );
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Bearer t0k")
    );
    // To the registry's own origin, with its credential, read within the
    // blob's bound.
    let own = sent(
        flow.answer(response(
            307,
            &[("Location", "/v2/acme/app/blobs/moved")],
            b"",
        ))
        .unwrap(),
    );
    assert_eq!(
        url(&own),
        "https://registry.example/v2/acme/app/blobs/moved"
    );
    assert_eq!(header(&own, "authorization").as_deref(), Some("Bearer t0k"));
    assert_eq!(own.method, Method::Get);
    assert_eq!(own.most, Some(2));
    assert_eq!(
        own.url.redacted(),
        "https://registry.example[REDACTED:a URL the registry led to]"
    );
    // To storage it may redirect a blob to, without it.
    let stored = sent(
        flow.answer(response(
            302,
            &[("Location", "https://blobs.example/b?sig=s3cr3t")],
            b"",
        ))
        .unwrap(),
    );
    assert_eq!(url(&stored), "https://blobs.example/b?sig=s3cr3t");
    assert_eq!(header(&stored, "authorization"), None);
    assert_eq!(stored.most, Some(2));
    assert!(!format!("{flow:?}").contains("s3cr3t"));
}

#[test]
fn a_blob_redirected_to_the_registry_keeps_its_credential_where_the_registry_is_also_storage() {
    // A registry may name its own origin among those it redirects a blob
    // to; a redirect there is still to the registry, and is sent with its
    // credential.
    let registry = registry(Limits::default().blob(16))
        .redirecting(["https://registry.example"])
        .unwrap();
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    let digest = Artifact::config().digest().clone();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example""#;
    let mut flow = session.blob(&digest, Some(2)).unwrap();
    flow.start();
    sent(
        flow.answer(response(401, &[("WWW-Authenticate", challenge)], b""))
            .unwrap(),
    );
    sent(
        flow.answer(response(200, &[], br#"{"token":"t0k"}"#))
            .unwrap(),
    );
    let own = sent(
        flow.answer(response(
            307,
            &[("Location", "/v2/acme/app/blobs/moved")],
            b"",
        ))
        .unwrap(),
    );
    assert_eq!(header(&own, "authorization").as_deref(), Some("Bearer t0k"));
}

/// A session of `acme/app`, which may redirect a blob to
/// `https://blobs.example`.
fn stored() -> Session {
    let registry = registry(Limits::default().blob(16))
        .redirecting(["https://blobs.example"])
        .unwrap();
    Session::pull(&registry, "acme/app").unwrap()
}

#[test]
fn a_blob_s_storage_answers_for_itself_and_is_followed_on_a_few_times() {
    let mut session = stored();
    let digest = Artifact::config().digest().clone();
    let challenge = r#"Bearer realm="https://registry.example/token",service="registry.example""#;
    // Storage's answer is the blob's own: a 401 there is no challenge.
    let mut refused = session.blob(&digest, Some(2)).unwrap();
    refused.start();
    sent(
        refused
            .answer(response(
                307,
                &[("Location", "https://blobs.example/b")],
                b"",
            ))
            .unwrap(),
    );
    let error = refused
        .answer(response(401, &[("WWW-Authenticate", challenge)], b""))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (Kind::Answered, Some(401))
    );
    // A redirect from storage is read against storage's URL.
    let mut onward = session.blob(&digest, Some(2)).unwrap();
    onward.start();
    sent(
        onward
            .answer(response(
                307,
                &[("Location", "https://blobs.example/a/b")],
                b"",
            ))
            .unwrap(),
    );
    let next = sent(
        onward
            .answer(response(307, &[("Location", "c")], b""))
            .unwrap(),
    );
    assert_eq!(url(&next), "https://blobs.example/a/c");
    let (found, _) = driven(onward, vec![response(200, &[], b"{}")]);
    assert_eq!(found, Ok(Some(b"{}".to_vec())));
    // Past the most redirects, a loop ends where it is.
    let mut looping = session.blob(&digest, Some(2)).unwrap();
    looping.start();
    for _ in 0..MOST_REDIRECTS {
        sent(
            looping
                .answer(response(
                    307,
                    &[("Location", "https://blobs.example/b")],
                    b"",
                ))
                .unwrap(),
        );
    }
    let error = looping
        .answer(response(
            307,
            &[("Location", "https://blobs.example/b")],
            b"",
        ))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.origin()),
        (Kind::Redirected, Some("https://blobs.example"))
    );
    // A HEAD stays a HEAD, and reads no body.
    let mut exists = session.exists(&digest);
    exists.start();
    let head = sent(
        exists
            .answer(response(
                307,
                &[("Location", "https://blobs.example/b")],
                b"",
            ))
            .unwrap(),
    );
    assert_eq!(head.method, Method::Head);
    assert_eq!(header(&head, "authorization"), None);
    let found = exists.answer(response(200, &[("Content-Length", "2")], b""));
    assert!(matches!(found, Ok(Step::Done(Some(2)))));
}

#[test]
fn a_blob_under_a_path_follows_a_redirect_to_its_origin_with_its_credential() {
    let under = Registry::under("https://proxy.example/registry").unwrap();
    let mut session = Session::pull(&under, "acme/app").unwrap();
    let digest = Artifact::config().digest().clone();
    let mut flow = session.blob(&digest, Some(2)).unwrap();
    assert_eq!(
        url(&flow.start()),
        format!("https://proxy.example/registry/v2/acme/app/blobs/{digest}")
    );
    let moved = sent(
        flow.answer(response(307, &[("Location", "/elsewhere/blob")], b""))
            .unwrap(),
    );
    assert_eq!(url(&moved), "https://proxy.example/elsewhere/blob");
    let (found, _) = driven(flow, vec![response(200, &[], b"{}")]);
    assert_eq!(found, Ok(Some(b"{}".to_vec())));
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

#[test]
fn json_is_read_with_each_key_once_and_within_its_depth() {
    type Map = std::collections::BTreeMap<String, String>;
    let read: Map = json(br#"{"a":"1","b":"2"}"#).unwrap();
    assert_eq!(read.len(), 2);
    for body in [
        br#"{"a":"1","a":"2"}"#.as_slice(),
        b"{\"a\":\"\xff\"}",
        b"not json",
    ] {
        let refused = json::<Map>(body).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed);
    }
    let deep = format!("{}{}", "[".repeat(129), "]".repeat(129));
    let refused = json::<Vec<serde_json::Value>>(deep.as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}
