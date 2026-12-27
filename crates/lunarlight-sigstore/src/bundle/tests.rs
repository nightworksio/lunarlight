use serde_json::{Value, json};

use super::*;
use crate::testing::{BUNDLE, STAMPED, edited};

fn read(json: &str, edit: impl FnOnce(&mut Value)) -> Result<Bundle, Kind> {
    Bundle::from_json(&edited(json, edit)).map_err(|error| error.reason())
}

#[test]
fn a_bundle_shows_what_it_is_and_not_what_it_says() {
    let message = read(BUNDLE, |_| {}).unwrap();
    assert_eq!(
        format!("{message:?}"),
        r#"Bundle { content: "message", entries: 1, timestamps: 0, .. }"#
    );
    let envelope = read(STAMPED, |_| {}).unwrap();
    assert_eq!(
        format!("{envelope:?}"),
        r#"Bundle { content: "envelope", entries: 1, timestamps: 1, .. }"#
    );
}

#[test]
fn a_bundle_that_is_not_written_as_one_is_refused() {
    let edits: [fn(&mut Value); 15] = [
        |bundle| bundle["verificationMaterial"] = Value::Null,
        |bundle| bundle["messageSignature"]["signature"] = json!("!"),
        |bundle| bundle["messageSignature"]["messageDigest"]["algorithm"] = json!("SHA1"),
        |bundle| bundle["messageSignature"]["messageDigest"]["digest"] = json!("!"),
        |bundle| bundle["verificationMaterial"]["certificate"]["rawBytes"] = json!("!"),
        |bundle| {
            let certificate = bundle["verificationMaterial"]["certificate"].clone();
            bundle["verificationMaterial"]["x509CertificateChain"] =
                json!({ "certificates": [certificate] });
        },
        |bundle| {
            bundle["dsseEnvelope"] =
                json!({ "payload": "", "payloadType": "", "signatures": [{ "sig": "" }] });
        },
        |bundle| {
            bundle["verificationMaterial"]["timestampVerificationData"] =
                json!({ "rfc3161Timestamps": [{ "signedTimestamp": "!" }] });
        },
        |bundle| entry(bundle)["logId"]["keyId"] = json!("!"),
        |bundle| entry(bundle)["canonicalizedBody"] = json!("!"),
        |bundle| entry(bundle)["integratedTime"] = json!("-1"),
        |bundle| entry(bundle)["inclusionPromise"]["signedEntryTimestamp"] = json!("!"),
        |bundle| entry(bundle)["inclusionProof"]["hashes"][0] = json!("AAAA"),
        |bundle| entry(bundle)["inclusionProof"]["treeSize"] = json!("-1"),
        |bundle| entry(bundle)["inclusionProof"]["rootHash"] = json!("!"),
    ];
    for (number, edit) in edits.into_iter().enumerate() {
        assert_eq!(read(BUNDLE, edit), Err(Kind::Bundle), "{number}");
    }
    let twice = BUNDLE.replacen('{', r#"{"mediaType":"a","#, 1);
    let refused = Bundle::from_json(twice.as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Bundle);
    let empty = read(BUNDLE, |bundle| {
        let material = &mut bundle["verificationMaterial"];
        material["certificate"] = Value::Null;
        material["x509CertificateChain"] = json!({});
        bundle["mediaType"] = json!("application/vnd.dev.sigstore.bundle+json;version=0.2");
    });
    assert_eq!(empty, Err(Kind::Bundle));
}

/// The one entry of `bundle`.
fn entry(bundle: &mut Value) -> &mut Value {
    &mut bundle["verificationMaterial"]["tlogEntries"][0]
}

#[test]
fn a_bundle_comes_with_no_more_entries_or_timestamps_than_the_bound() {
    let entries = |count: usize| {
        read(BUNDLE, |bundle| {
            let one = entry(bundle).clone();
            bundle["verificationMaterial"]["tlogEntries"] = Value::Array(vec![one; count]);
        })
    };
    assert_eq!(entries(MOST_WITNESSES).unwrap().entries.len(), 16);
    assert_eq!(entries(MOST_WITNESSES + 1), Err(Kind::Bundle));
    let stamps = |count: usize| {
        read(BUNDLE, |bundle| {
            let stamps = vec![json!({ "signedTimestamp": "" }); count];
            bundle["verificationMaterial"]["timestampVerificationData"] =
                json!({ "rfc3161Timestamps": stamps });
        })
    };
    assert_eq!(stamps(MOST_WITNESSES).unwrap().stamps.len(), 16);
    assert_eq!(stamps(MOST_WITNESSES + 1), Err(Kind::Bundle));
}

#[test]
fn a_proof_holds_no_more_hashes_than_the_bound() {
    let hashes = |count: usize| {
        read(BUNDLE, |bundle| {
            let proof = &mut entry(bundle)["inclusionProof"];
            let one = proof["hashes"][0].clone();
            proof["hashes"] = Value::Array(vec![one; count]);
        })
    };
    assert!(hashes(crate::MOST_PROOF_HASHES).is_ok());
    assert_eq!(hashes(crate::MOST_PROOF_HASHES + 1), Err(Kind::Bundle));
}

#[test]
fn a_bundle_past_its_bytes_is_not_read() {
    assert_eq!(MOST_BUNDLE_BYTES, 16_777_216);
    let padded = |length: usize| {
        let padding = length.saturating_sub(BUNDLE.len());
        let text = format!("{BUNDLE}{}", " ".repeat(padding));
        Bundle::from_json(text.as_bytes())
    };
    assert!(padded(MOST_BUNDLE_BYTES).is_ok());
    assert!(padded(MOST_BUNDLE_BYTES + 1).is_err());
}
