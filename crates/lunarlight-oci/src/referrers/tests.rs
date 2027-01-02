use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::registry::Limits;
use crate::testing::{driven, sent, session, url};

const BASE: &str = "https://registry.example/v2/acme/app";

/// The subject every case asks about.
const SUBJECT: &str = "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

const BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

const CHALLENGE: &str =
    r#"Bearer realm="https://registry.example/token",service="registry.example""#;

fn subject() -> Digest {
    Digest::parse(SUBJECT).unwrap()
}

/// A referrer of `artifact_type`, the manifest whose bytes are `name`.
fn entry(name: &str, artifact_type: &str) -> serde_json::Value {
    serde_json::json!({
        "mediaType": media::OCI_MANIFEST,
        "digest": Digest::sha256(name.as_bytes()).to_string(),
        "size": name.len(),
        "artifactType": artifact_type,
    })
}

fn index(entries: &[serde_json::Value]) -> Vec<u8> {
    serde_json::json!({
        "schemaVersion": 2,
        "mediaType": media::OCI_INDEX,
        "manifests": entries,
    })
    .to_string()
    .into_bytes()
}

/// Cosign's signature manifest.
fn signed() -> Vec<u8> {
    serde_json::json!({
        "schemaVersion": 2,
        "mediaType": media::OCI_MANIFEST,
        "config": {
            "mediaType": "application/vnd.oci.image.config.v1+json",
            "digest": Digest::sha256(b"config").to_string(),
            "size": 6,
        },
        "layers": [],
        "annotations": { "made": "by cosign" },
    })
    .to_string()
    .into_bytes()
}

fn digests(found: &[Descriptor]) -> Vec<String> {
    found
        .iter()
        .map(|found| found.digest().to_string())
        .collect()
}

#[test]
fn the_api_is_asked_for_an_index_and_paged_by_its_link() {
    let mut session = session(Limits::default());
    let mut flow = session.referrers(&subject(), None);
    let first = flow.start();
    assert_eq!(header(&first, "accept").as_deref(), Some(media::OCI_INDEX));
    let (found, asked) = driven(
        flow,
        vec![
            response(
                200,
                &[("Link", r#"</v2/acme/app/referrers/x?page=2>; rel="next""#)],
                index(&[entry("a", BUNDLE)]),
            ),
            response(200, &[], index(&[entry("b", BUNDLE)])),
            response(404, &[], b""),
        ],
    );
    let found = found.unwrap();
    assert_eq!(
        digests(&found),
        [
            Digest::sha256(b"a").to_string(),
            Digest::sha256(b"b").to_string()
        ]
    );
    assert_eq!(found[0].artifact_type(), Some(BUNDLE));
    assert_eq!(
        asked,
        [
            format!("{BASE}/referrers/{SUBJECT}"),
            format!("{BASE}/referrers/x?page=2"),
            format!(
                "{BASE}/manifests/sha256-44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a.sig"
            ),
        ]
    );
}

#[test]
fn a_page_the_registry_s_filter_left_empty_is_followed_by_its_link() {
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject(), Some(BUNDLE)),
        vec![
            response(
                200,
                &[("Link", r#"</v2/acme/app/referrers/x?page=2>; rel="next""#)],
                index(&[]),
            ),
            response(200, &[], index(&[entry("a", BUNDLE)])),
        ],
    );
    assert_eq!(digests(&found.unwrap()), [Digest::sha256(b"a").to_string()]);
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_page_as_full_as_a_listing_asks_is_not_followed_by_its_last() {
    let mut session = session(Limits::default().page(1));
    let (found, asked) = driven(
        session.referrers(&subject(), Some(BUNDLE)),
        vec![response(200, &[], index(&[entry("a", BUNDLE)]))],
    );
    assert_eq!(found.unwrap().len(), 1);
    assert_eq!(
        asked,
        [format!(
            "{BASE}/referrers/{SUBJECT}?artifactType=application%2Fvnd.dev.sigstore.bundle.v0.3%2Bjson"
        )]
    );
}

#[test]
fn where_the_api_is_not_served_the_tag_schema_s_index_is_read() {
    let mut session = session(Limits::default());
    let mut flow = session.referrers(&subject(), None);
    flow.start();
    let tagged = sent(flow.answer(response(404, &[], b"")).unwrap());
    assert_eq!(
        url(&tagged),
        format!(
            "{BASE}/manifests/sha256-44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
        )
    );
    assert_eq!(url(&flow.start()), url(&tagged));
    let signed_asked = sent(
        flow.answer(response(200, &[], index(&[entry("a", BUNDLE)])))
            .unwrap(),
    );
    assert_eq!(url(&flow.start()), url(&signed_asked));
    let Step::Done(found) = flow.answer(response(200, &[], signed())).unwrap() else {
        panic!("the flow asks for more");
    };
    assert_eq!(found.len(), 2);
    let signature = &found[1];
    assert_eq!(signature.digest(), &Digest::sha256(&signed()));
    assert_eq!(signature.media_type(), media::OCI_MANIFEST);
    assert_eq!(signature.size(), u64::try_from(signed().len()).unwrap());
    assert_eq!(signature.artifact_type(), Some(COSIGN_SIGNATURE));
    assert_eq!(
        signature.annotations().get("made").map(String::as_str),
        Some("by cosign")
    );
}

#[test]
fn a_registry_with_neither_list_nor_signature_has_no_referrers() {
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject(), None),
        vec![
            response(404, &[], b""),
            response(404, &[], b""),
            response(404, &[], b""),
        ],
    );
    assert_eq!(found.unwrap(), []);
    assert_eq!(asked.len(), 3);
}

#[test]
fn each_request_is_challenged_and_asked_again_with_its_token() {
    let mut session = session(Limits::default());
    let mut flow = session.referrers(&subject(), None);
    flow.start();
    let challenged = || response(401, &[("WWW-Authenticate", CHALLENGE)], b"");
    let token = || response(200, &[], br#"{"token":"t"}"#);
    sent(flow.answer(challenged()).unwrap());
    sent(flow.answer(token()).unwrap());
    sent(flow.answer(response(404, &[], b"")).unwrap());
    sent(flow.answer(challenged()).unwrap());
    let tagged = sent(flow.answer(token()).unwrap());
    assert_eq!(
        header(&tagged, "authorization").as_deref(),
        Some("Bearer t")
    );
    sent(flow.answer(response(404, &[], b"")).unwrap());
    sent(flow.answer(challenged()).unwrap());
    sent(flow.answer(token()).unwrap());
    let Step::Done(found) = flow.answer(response(404, &[], b"")).unwrap() else {
        panic!("the flow asks for more");
    };
    assert_eq!(found, []);
}

#[test]
fn a_subject_of_sha512_is_kept_under_a_tag_cut_short_and_has_no_cosign_tag() {
    let subject = Digest::of(Algorithm::Sha512, b"x");
    let encoded = subject.encoded().to_owned();
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject, None),
        vec![response(404, &[], b""), response(404, &[], b"")],
    );
    assert_eq!(found.unwrap(), []);
    assert_eq!(
        asked.last().map(String::as_str),
        Some(format!("{BASE}/manifests/sha512-{}", &encoded[..64]).as_str())
    );
}

#[test]
fn a_type_asked_for_keeps_those_of_it_and_asks_cosign_only_for_its_own() {
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject(), Some(BUNDLE)),
        vec![response(
            200,
            &[],
            index(&[entry("a", BUNDLE), entry("b", "application/spdx+json")]),
        )],
    );
    assert_eq!(digests(&found.unwrap()), [Digest::sha256(b"a").to_string()]);
    assert_eq!(asked.len(), 1);

    let mut session = self::session(Limits::default());
    let (found, _) = driven(
        session.referrers(&subject(), Some(COSIGN_SIGNATURE)),
        vec![
            response(200, &[], index(&[entry("a", BUNDLE)])),
            response(200, &[], signed()),
        ],
    );
    assert_eq!(
        digests(&found.unwrap()),
        [Digest::sha256(&signed()).to_string()]
    );
}

/// A manifest whose config is of the media type `config`, of
/// `artifact_type` where it says one.
fn untold(artifact_type: Option<&str>, config: &str) -> Vec<u8> {
    let mut written: serde_json::Value = serde_json::from_slice(&signed()).unwrap();
    written["config"]["mediaType"] = config.into();
    if let Some(artifact_type) = artifact_type {
        written["artifactType"] = artifact_type.into();
    }
    written.to_string().into_bytes()
}

/// The entry of `manifest`, of `media_type`, listed without its type.
fn untyped(manifest: &[u8], media_type: &str) -> serde_json::Value {
    serde_json::json!({
        "mediaType": media_type,
        "digest": Digest::sha256(manifest).to_string(),
        "size": manifest.len(),
    })
}

#[test]
fn a_referrer_listed_without_the_type_asked_for_is_read_for_its_own() {
    let says = untold(Some(BUNDLE), media::OCI_EMPTY);
    let of_config = untold(None, BUNDLE);
    let other = untold(None, "application/spdx+json");
    let gone = untold(Some(BUNDLE), "application/gone");
    let listed = index(&[
        untyped(&says, media::OCI_MANIFEST),
        untyped(&of_config, media::OCI_MANIFEST),
        untyped(&other, media::OCI_MANIFEST),
        untyped(&gone, media::OCI_MANIFEST),
        untyped(b"an index", media::OCI_INDEX),
    ]);
    // By the API, and by the index of the tag schema.
    for before in [
        vec![response(200, &[], listed.clone())],
        vec![response(404, &[], b""), response(200, &[], listed.clone())],
    ] {
        let lists = before.len();
        let mut answers = before;
        answers.extend([
            response(200, &[], says.clone()),
            response(200, &[], of_config.clone()),
            response(200, &[], other.clone()),
            response(404, &[], b""),
        ]);
        let mut session = session(Limits::default());
        let (found, asked) = driven(session.referrers(&subject(), Some(BUNDLE)), answers);
        let found = found.unwrap();
        assert_eq!(
            digests(&found),
            [&says, &of_config].map(|bytes| Digest::sha256(bytes).to_string())
        );
        for referrer in &found {
            assert_eq!(referrer.artifact_type(), Some(BUNDLE));
            assert_eq!(referrer.annotations()["made"], "by cosign");
        }
        assert_eq!(asked.len(), lists + 4);
    }

    // Where every type is asked for, it is handed over as it was listed.
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject(), None),
        vec![response(200, &[], listed), response(404, &[], b"")],
    );
    let found = found.unwrap();
    assert_eq!((found.len(), asked.len()), (5, 2));
    assert!(found.iter().all(|one| one.artifact_type().is_none()));
}

#[test]
fn an_untyped_referrer_that_is_an_index_after_all_is_passed_over() {
    let itself = index(&[]);
    let listed = index(&[untyped(&itself, media::OCI_MANIFEST)]);
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.referrers(&subject(), Some(BUNDLE)),
        vec![
            response(200, &[], listed),
            response(200, &[], itself),
            response(404, &[], b""),
        ],
    );
    assert_eq!(digests(&found.unwrap()), Vec::<String>::new());
    assert_eq!(asked.len(), 2);
}

#[test]
fn an_untyped_referrer_is_challenged_as_any_request_and_listed_once() {
    let says = untold(Some(BUNDLE), media::OCI_EMPTY);
    let entry = untyped(&says, media::OCI_MANIFEST);
    let mut session = session(Limits::default());
    let mut flow = session.referrers(&subject(), Some(BUNDLE));
    flow.start();
    let listed = response(200, &[], index(std::slice::from_ref(&entry)));
    let asked = sent(flow.answer(listed).unwrap());
    assert_eq!(url(&flow.start()), url(&asked));
    let challenged = response(401, &[("WWW-Authenticate", CHALLENGE)], b"");
    sent(flow.answer(challenged).unwrap());
    let token = response(200, &[], br#"{"token":"t"}"#);
    assert_eq!(url(&sent(flow.answer(token).unwrap())), url(&asked));

    let mut session = self::session(Limits::default());
    let twice = index(&[entry.clone(), entry]);
    let (found, _) = driven(
        session.referrers(&subject(), Some(BUNDLE)),
        vec![response(200, &[], twice)],
    );
    assert_eq!(found.map_err(Kind::name), Err("repeated"));
}

#[test]
fn more_untyped_referrers_than_are_read_are_refused() {
    let listed = |count: usize| {
        let manifests: Vec<Vec<u8>> = (0..count)
            .map(|at| untold(None, &format!("application/{at}")))
            .collect();
        let each = manifests.iter();
        let entries: Vec<_> = each
            .map(|bytes| untyped(bytes, media::OCI_MANIFEST))
            .collect();
        let mut answers = vec![response(200, &[], index(&entries))];
        let each = manifests.iter();
        answers.extend(each.map(|bytes| response(200, &[], bytes.clone())));
        let mut session = session(Limits::default());
        let (found, _) = driven(session.referrers(&subject(), Some(BUNDLE)), answers);
        found.map(|found| found.len()).map_err(Kind::name)
    };
    assert_eq!(listed(MOST_UNTYPED), Ok(0));
    assert_eq!(listed(MOST_UNTYPED + 1), Err("too_many"));
}

#[test]
fn a_signature_the_listing_names_already_is_found_once() {
    let mut session = session(Limits::default());
    let listed = serde_json::json!({
        "mediaType": media::OCI_MANIFEST,
        "digest": Digest::sha256(&signed()).to_string(),
        "size": signed().len(),
        "artifactType": COSIGN_SIGNATURE,
    });
    let (found, _) = driven(
        session.referrers(&subject(), None),
        vec![
            response(200, &[], index(&[listed])),
            response(200, &[], signed()),
        ],
    );
    assert_eq!(found.unwrap().len(), 1);
}

#[test]
fn a_listing_that_is_no_index_repeats_or_holds_too_many_is_refused() {
    let image = signed();
    let twice = index(&[entry("a", BUNDLE), entry("a", BUNDLE)]);
    for (answers, kind) in [
        (vec![response(200, &[], image.clone())], "wrong_form"),
        (
            vec![response(404, &[], b""), response(200, &[], image.clone())],
            "wrong_form",
        ),
        (vec![response(200, &[], twice.clone())], "repeated"),
        (
            vec![response(404, &[], b""), response(200, &[], twice)],
            "repeated",
        ),
        (vec![response(500, &[], b"")], "answered"),
        (vec![response(200, &[], b"{}")], "malformed"),
        (
            vec![
                response(404, &[], b""),
                response(404, &[], b""),
                response(200, &[], b"{}"),
            ],
            "malformed",
        ),
    ] {
        let mut session = session(Limits::default());
        let (found, _) = driven(session.referrers(&subject(), None), answers);
        assert_eq!(found.map_err(Kind::name), Err(kind));
    }
    let two = index(&[entry("a", BUNDLE), entry("b", BUNDLE)]);
    for answers in [
        vec![response(200, &[], two.clone())],
        vec![response(404, &[], b""), response(200, &[], two)],
        vec![
            response(200, &[], index(&[entry("a", BUNDLE)])),
            response(200, &[], signed()),
        ],
    ] {
        let mut session = session(Limits::default().referrers(1));
        let (found, _) = driven(session.referrers(&subject(), None), answers);
        assert_eq!(found.map_err(Kind::name), Err("too_many"));
    }
}

#[test]
fn the_flow_shows_what_it_asks_about_and_where_it_is() {
    let mut session = session(Limits::default());
    let flow = session.referrers(&subject(), Some(BUNDLE));
    let shown = format!("{flow:?}");
    assert!(shown.starts_with("Referrers { session: "), "{shown}");
    assert!(shown.contains(BUNDLE), "{shown}");
    assert!(shown.contains("stage: Listed("), "{shown}");
}
