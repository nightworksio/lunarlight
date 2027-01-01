use lunarlight_testkit::exchange::response;

use super::*;
use crate::media::{OCI_INDEX, OCI_MANIFEST, SIGSTORE_BUNDLE};
use crate::registry::Limits;
use crate::testing::{driven, sent, session, url};

const BASE: &str = "https://registry.example/v2/acme/app";

/// The image every case asks about.
const HEX: &str = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

fn subject() -> Digest {
    Digest::parse(&format!("sha256:{HEX}")).unwrap()
}

/// A manifest whose layers are `layers`, each a media type and its bytes.
fn manifest(layers: &[(&str, &str)]) -> Vec<u8> {
    let layers: Vec<serde_json::Value> = layers
        .iter()
        .map(|(media_type, bytes)| {
            serde_json::json!({
                "mediaType": media_type,
                "digest": Digest::sha256(bytes.as_bytes()).to_string(),
                "size": bytes.len(),
                "annotations": { "of": bytes },
            })
        })
        .collect();
    serde_json::json!({
        "schemaVersion": 2,
        "mediaType": OCI_MANIFEST,
        "config": {
            "mediaType": "application/vnd.oci.empty.v1+json",
            "digest": Digest::sha256(b"{}").to_string(),
            "size": 2,
        },
        "layers": layers,
    })
    .to_string()
    .into_bytes()
}

/// The listing of `manifests`, each of an artifact type.
fn index(manifests: &[(&str, &[u8])]) -> Vec<u8> {
    let manifests: Vec<serde_json::Value> = manifests
        .iter()
        .map(|(artifact_type, bytes)| {
            serde_json::json!({
                "mediaType": OCI_MANIFEST,
                "digest": Digest::sha256(bytes).to_string(),
                "size": bytes.len(),
                "artifactType": artifact_type,
            })
        })
        .collect();
    serde_json::json!({
        "schemaVersion": 2,
        "mediaType": OCI_INDEX,
        "manifests": manifests,
    })
    .to_string()
    .into_bytes()
}

/// `manifest` with `artifact_type`, where it says one, and a config of the
/// media type `config`.
fn saying(manifest: &[u8], artifact_type: Option<&str>, config: &str) -> Vec<u8> {
    let mut written: serde_json::Value = serde_json::from_slice(manifest).unwrap();
    if let Some(artifact_type) = artifact_type {
        written["artifactType"] = artifact_type.into();
    }
    written["config"]["mediaType"] = config.into();
    written.to_string().into_bytes()
}

/// The listing of `manifests`, none with its type.
fn untyped(manifests: &[&[u8]]) -> Vec<u8> {
    let entries: Vec<(&str, &[u8])> = manifests.iter().map(|bytes| ("", *bytes)).collect();
    index(&entries)
}

fn told(found: &[Signed]) -> Vec<(&'static str, String)> {
    let found = found.iter();
    found
        .map(|signed| {
            let bytes = String::from_utf8(signed.bytes().to_vec()).unwrap();
            assert_eq!(signed.annotations()["of"], bytes);
            assert_eq!(signed.layer().digest(), &Digest::sha256(signed.bytes()));
            (signed.form().as_str(), bytes)
        })
        .collect()
}

#[test]
fn a_layer_is_a_signature_by_its_media_type() {
    for (media_type, form) in [
        (SIGSTORE_BUNDLE, Some(SignedForm::Bundle)),
        (
            "application/vnd.dev.sigstore.bundle+json;version=0.3",
            Some(SignedForm::Bundle),
        ),
        (COSIGN_PAYLOAD, Some(SignedForm::Signature)),
        (DSSE_ENVELOPE, Some(SignedForm::Attestation)),
        ("application/vnd.oci.image.layer.v1.tar", None),
    ] {
        assert_eq!(SignedForm::of(media_type), form, "{media_type}");
    }
}

#[test]
fn signatures_are_fetched_of_the_attestations_tag_and_of_each_referrer() {
    let bundle = manifest(&[(SIGSTORE_BUNDLE, "bundle")]);
    let statement = manifest(&[(DSSE_ENVELOPE, "listed")]);
    let bill = manifest(&[(SIGSTORE_BUNDLE, "of another kind")]);
    let signature = manifest(&[
        (COSIGN_PAYLOAD, "signature"),
        ("application/json", "passed over"),
    ]);
    let attestation = manifest(&[(DSSE_ENVELOPE, "tagged")]);
    let listed = index(&[
        (SIGSTORE_BUNDLE, &bundle),
        ("application/spdx+json", &bill),
        (IN_TOTO, &statement),
    ]);
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.signatures(&subject()),
        vec![
            response(200, &[], listed),
            response(200, &[], signature.clone()),
            response(200, &[], attestation),
            response(200, &[], "tagged"),
            response(200, &[], bundle.clone()),
            response(200, &[], "bundle"),
            response(200, &[], statement.clone()),
            response(200, &[], "listed"),
            response(200, &[], signature.clone()),
            response(200, &[], "signature"),
        ],
    );
    let expected = [
        ("attestation", "tagged"),
        ("bundle", "bundle"),
        ("attestation", "listed"),
        ("signature", "signature"),
    ]
    .map(|(form, bytes)| (form, bytes.to_owned()));
    assert_eq!(told(&found.unwrap()), expected);
    let blob = |bytes: &str| format!("{BASE}/blobs/{}", Digest::sha256(bytes.as_bytes()));
    let named = |bytes: &[u8]| format!("{BASE}/manifests/{}", Digest::sha256(bytes));
    assert_eq!(
        asked,
        [
            format!("{BASE}/referrers/sha256:{HEX}"),
            format!("{BASE}/manifests/sha256-{HEX}.sig"),
            format!("{BASE}/manifests/sha256-{HEX}.att"),
            blob("tagged"),
            named(&bundle),
            blob("bundle"),
            named(&statement),
            blob("listed"),
            named(&signature),
            blob("signature"),
        ]
    );
}

#[test]
fn an_attestation_that_is_tagged_and_listed_is_read_once() {
    let attestation = manifest(&[(DSSE_ENVELOPE, "one")]);
    let mut session = session(Limits::default());
    let (found, _) = driven(
        session.signatures(&subject()),
        vec![
            response(200, &[], index(&[(IN_TOTO, &attestation)])),
            response(404, &[], ""),
            response(200, &[], attestation.clone()),
            response(200, &[], "one"),
        ],
    );
    let expected = [("attestation", "one".to_owned())];
    assert_eq!(told(&found.unwrap()), expected);
}

#[test]
fn what_the_registry_has_not_and_what_holds_no_layer_is_passed_over() {
    let gone = manifest(&[(SIGSTORE_BUNDLE, "gone")]);
    let half = manifest(&[(SIGSTORE_BUNDLE, "half"), (SIGSTORE_BUNDLE, "kept")]);
    let listed = index(&[(SIGSTORE_BUNDLE, &gone), (SIGSTORE_BUNDLE, &half)]);
    let mut session = session(Limits::default());
    let (found, _) = driven(
        session.signatures(&subject()),
        vec![
            response(200, &[], listed),
            response(404, &[], ""),
            // An index under the tag, which has no layers.
            response(200, &[], index(&[])),
            response(404, &[], ""),
            response(200, &[], half.clone()),
            response(404, &[], ""),
            response(200, &[], "kept"),
        ],
    );
    assert_eq!(told(&found.unwrap()), [("bundle", "kept".to_owned())]);
}

#[test]
fn a_referrer_listed_without_its_type_is_read_and_told_by_what_it_says() {
    let kept = |bytes: &str| manifest(&[(SIGSTORE_BUNDLE, bytes)]);
    let bill = "application/spdx+json";
    for (artifact_type, config, signs) in [
        (Some(SIGSTORE_BUNDLE), OCI_EMPTY, true),
        (None, COSIGN_SIGNATURE, true),
        // What the config says no more of, its layers do.
        (None, OCI_EMPTY, true),
        (Some(""), OCI_IMAGE_CONFIG, true),
        (None, DOCKER_IMAGE_CONFIG, true),
        (Some(bill), OCI_EMPTY, false),
        (None, bill, false),
    ] {
        let one = saying(&kept("one"), artifact_type, config);
        for listed in [untyped(&[&one]), index(&[(OCI_IMAGE_CONFIG, &one)])] {
            let mut answers = vec![
                response(200, &[], listed),
                response(404, &[], ""),
                response(404, &[], ""),
                response(200, &[], one.clone()),
            ];
            if signs {
                answers.push(response(200, &[], "one"));
            }
            let mut session = session(Limits::default());
            let (found, asked) = driven(session.signatures(&subject()), answers);
            assert_eq!(
                found.unwrap().len(),
                usize::from(signs),
                "{artifact_type:?} {config}"
            );
            let read = format!("{BASE}/manifests/{}", Digest::sha256(&one));
            assert!(asked.contains(&read), "{asked:?}");
        }
    }
}

#[test]
fn a_manifest_listed_as_a_signature_is_one_whatever_it_says() {
    let one = manifest(&[(SIGSTORE_BUNDLE, "one")]);
    let one = saying(&one, Some("application/spdx+json"), OCI_EMPTY);
    let mut session = session(Limits::default());
    let (found, _) = driven(
        session.signatures(&subject()),
        vec![
            response(200, &[], index(&[(SIGSTORE_BUNDLE, &one)])),
            response(404, &[], ""),
            response(404, &[], ""),
            response(200, &[], one.clone()),
            response(200, &[], "one"),
        ],
    );
    assert_eq!(told(&found.unwrap()), [("bundle", "one".to_owned())]);
}

#[test]
fn an_index_listed_without_its_type_is_not_read() {
    let mut listed: serde_json::Value =
        serde_json::from_slice(&untyped(&[index(&[]).as_slice()])).unwrap();
    listed["manifests"][0]["mediaType"] = OCI_INDEX.into();
    let mut session = session(Limits::default());
    let (found, asked) = driven(
        session.signatures(&subject()),
        vec![
            response(200, &[], listed.to_string()),
            response(404, &[], ""),
            response(404, &[], ""),
        ],
    );
    assert_eq!(found, Ok(Vec::new()));
    assert_eq!(asked.len(), 3);
}

#[test]
fn more_untyped_referrers_than_are_read_are_told_and_not_taken_for_none() {
    let listed = |count: usize| {
        let manifests: Vec<Vec<u8>> = (0..count)
            .map(|at| manifest(&[("application/json", &at.to_string())]))
            .collect();
        let entries: Vec<&[u8]> = manifests.iter().map(Vec::as_slice).collect();
        let mut answers = vec![
            response(200, &[], untyped(&entries)),
            response(404, &[], ""),
            response(404, &[], ""),
        ];
        let each = manifests.iter();
        answers.extend(each.map(|bytes| response(200, &[], bytes.clone())));
        let mut session = session(Limits::default());
        let (found, _) = driven(session.signatures(&subject()), answers);
        found.map(|found| found.len())
    };
    assert_eq!(listed(MOST_SIGNATURES), Ok(0));
    assert_eq!(listed(MOST_SIGNATURES + 1), Err(Kind::TooMany));
}

#[test]
fn a_digest_that_has_no_tag_of_cosigns_is_asked_for_its_referrers_alone() {
    let subject = Digest::parse(&format!("sha512:{HEX}{HEX}")).unwrap();
    let mut session = session(Limits::default());
    let answers = vec![response(200, &[], index(&[]))];
    let (found, asked) = driven(session.signatures(&subject), answers);
    assert_eq!(found, Ok(Vec::new()));
    assert_eq!(asked, [format!("{BASE}/referrers/{subject}")]);
}

/// What the flow answers where cosign's tag of attestations holds
/// `attested` and nothing is listed.
fn tagged(attested: Vec<u8>, layers: Vec<&str>) -> Result<usize, Kind> {
    let mut answers = vec![
        response(200, &[], index(&[])),
        response(404, &[], ""),
        response(200, &[], attested),
    ];
    answers.extend(layers.into_iter().map(|bytes| response(200, &[], bytes)));
    let mut session = session(Limits::default());
    let (found, _) = driven(session.signatures(&subject()), answers);
    found.map(|found| found.len())
}

#[test]
fn no_more_signatures_are_fetched_than_the_bound() {
    let layers = |count: usize| manifest(&vec![(DSSE_ENVELOPE, "x"); count]);
    assert_eq!(
        tagged(layers(MOST_SIGNATURES), vec!["x"; MOST_SIGNATURES]),
        Ok(MOST_SIGNATURES)
    );
    assert_eq!(
        tagged(layers(MOST_SIGNATURES + 1), Vec::new()),
        Err(Kind::TooMany)
    );
}

#[test]
fn no_more_manifests_are_read_than_the_bound() {
    let listed = |count: usize| {
        let manifests: Vec<Vec<u8>> = (0..count)
            .map(|at| manifest(&[("application/json", &at.to_string())]))
            .collect();
        let entries: Vec<(&str, &[u8])> = manifests
            .iter()
            .map(|bytes| (SIGSTORE_BUNDLE, bytes.as_slice()))
            .collect();
        let mut answers = vec![
            response(200, &[], index(&entries)),
            response(404, &[], ""),
            response(404, &[], ""),
        ];
        answers.extend(
            manifests
                .iter()
                .map(|bytes| response(200, &[], bytes.clone())),
        );
        let mut session = session(Limits::default());
        let (found, _) = driven(session.signatures(&subject()), answers);
        found.map(|found| found.len())
    };
    assert_eq!(listed(MOST_SIGNATURES), Ok(0));
    assert_eq!(listed(MOST_SIGNATURES + 1), Err(Kind::TooMany));
}

#[test]
fn signatures_too_long_together_are_refused_before_one_is_fetched() {
    // Two layers said to be `first` and `second` bytes long, one more byte
    // of which is another layer's.
    let sized = |said: [u64; 3]| {
        let mut written: serde_json::Value =
            serde_json::from_slice(&manifest(&[(DSSE_ENVELOPE, "x"); 3])).unwrap();
        for (at, size) in said.into_iter().enumerate() {
            written["layers"][at]["size"] = serde_json::json!(size);
        }
        tagged(written.to_string().into_bytes(), vec!["x"])
    };
    assert_eq!(MOST_SIGNATURES_BYTES, 67_108_864);
    let half = MOST_SIGNATURES_BYTES / 2;
    assert_eq!(sized([half, half, 1]), Err(Kind::TooLong));
    // Within the bound, the first is fetched, and is not as long as that.
    assert_eq!(sized([half, half, 0]), Err(Kind::WrongSize));
}

#[test]
fn a_token_that_ran_out_is_asked_for_again_wherever_the_flow_is() {
    let challenge = r#"Bearer realm="https://registry.example/token""#;
    let refused = || response(401, &[("WWW-Authenticate", challenge)], "");
    let token = || response(200, &[], r#"{"token":"t"}"#);
    let attestation = manifest(&[(DSSE_ENVELOPE, "one")]);
    let mut session = session(Limits::default());
    let mut flow = session.signatures(&subject());
    let mut asked = vec![url(&flow.start())];
    for answer in [
        response(200, &[], index(&[])),
        response(404, &[], ""),
        refused(),
        token(),
        response(200, &[], attestation),
        refused(),
        token(),
    ] {
        asked.push(url(&sent(flow.answer(answer).unwrap())));
        // Started again, it asks for what it is at.
        let started = url(&flow.start());
        assert!(asked.contains(&started), "{started}");
    }
    let tagged = format!("{BASE}/manifests/sha256-{HEX}.att");
    let layer = format!("{BASE}/blobs/{}", Digest::sha256(b"one"));
    let at = |url: &str| asked.iter().filter(|asked| *asked == url).count();
    assert_eq!((at(&tagged), at(&layer)), (2, 2), "{asked:?}");
    let Step::Done(found) = flow.answer(response(200, &[], "one")).unwrap() else {
        panic!("the last layer was read")
    };
    assert_eq!(told(&found), [("attestation", "one".to_owned())]);
}

#[test]
fn a_registry_that_refuses_is_not_one_without_signatures() {
    let mut session = session(Limits::default());
    let answers = vec![
        response(200, &[], index(&[])),
        response(404, &[], ""),
        response(500, &[], ""),
    ];
    let (found, _) = driven(session.signatures(&subject()), answers);
    assert_eq!(found, Err(Kind::Answered));
}
