use super::*;

const IMAGE: &str = "sha256:ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb";

fn signed(digest: &str, kind: &str) -> Vec<u8> {
    let payload = serde_json::json!({
        "critical": {
            "identity": { "docker-reference": "registry.example/acme/app" },
            "image": { "docker-manifest-digest": digest },
            "type": kind,
        },
        "optional": null,
    });
    serde_json::to_vec(&payload).unwrap()
}

#[test]
fn what_was_signed_is_cosigns_word_of_the_image() {
    let image = Artifact::digested(IMAGE).unwrap();
    let signs = |digest, kind| signs(&signed(digest, kind), &image).map_err(|error| error.reason());
    assert_eq!(signs(IMAGE, IMAGE_SIGNATURE), Ok(()));
    assert_eq!(signs(IMAGE, "atomic"), Err(Kind::Statement));
    assert_eq!(signs("sha256", IMAGE_SIGNATURE), Err(Kind::Statement));
    assert_eq!(signs("sha256:00", IMAGE_SIGNATURE), Err(Kind::Artifact));
    assert_eq!(signs("sha512:00", IMAGE_SIGNATURE), Err(Kind::Artifact));
}

#[test]
fn a_timestamp_annotation_is_the_answer_in_base64() {
    assert_eq!(
        timestamp(r#"{"SignedRFC3161Timestamp":"AAE="}"#),
        Some(vec![0, 1])
    );
    assert_eq!(timestamp(r#"{"SignedRFC3161Timestamp":"!"}"#), None);
    assert_eq!(timestamp("AAE="), None);
}

#[test]
fn an_entry_annotation_is_a_promise_and_no_proof() {
    let written = |stamp: &str, log: &str, body: &str| {
        format!(
            r#"{{"SignedEntryTimestamp":"{stamp}","Payload":{{"body":"{body}","integratedTime":5,"logIndex":7,"logID":"{log}"}}}}"#
        )
    };
    let read = entry(&written("AAE=", "0a0b", "AgM=")).unwrap();
    assert_eq!((read.index, read.at), (7, 5));
    assert_eq!(read.log, [0x0a, 0x0b]);
    assert_eq!(read.promise, Some(vec![0, 1]));
    assert_eq!(read.body, [2, 3]);
    assert!(read.unproven && read.proof.is_none() && read.named.is_none());

    assert!(entry(&written("!", "0a0b", "AgM=")).is_none());
    assert!(entry(&written("AAE=", "0a0", "AgM=")).is_none());
    assert!(entry(&written("AAE=", "0a0b", "!")).is_none());
}
