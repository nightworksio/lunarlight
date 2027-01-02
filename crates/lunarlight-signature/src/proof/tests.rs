//! Proofs made and read, held to the example the W3C publishes for the
//! cryptosuite and to documents written here.

use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::vectors::unhex;
use sha2::{Digest as _, Sha256};

use super::*;

/// The W3C's example document, as its test vectors write it.
pub(crate) const UNSIGNED: &str = r#"{
    "@context": [
        "https://www.w3.org/ns/credentials/v2",
        "https://www.w3.org/ns/credentials/examples/v2"
    ],
    "id": "urn:uuid:58172aac-d8ba-11ed-83dd-0b3aef56cc33",
    "type": ["VerifiableCredential", "AlumniCredential"],
    "name": "Alumni Credential",
    "description": "A minimum viable example of an Alumni Credential.",
    "issuer": "https://vc.example/issuers/5678",
    "validFrom": "2023-01-01T00:00:00Z",
    "credentialSubject": {
        "id": "did:example:abcdefgh",
        "alumniOf": "The School of Examples"
    }
}"#;

/// The same document carrying the W3C's proof of it.
pub(crate) const SIGNED: &str = r#"{
  "@context": [
    "https://www.w3.org/ns/credentials/v2",
    "https://www.w3.org/ns/credentials/examples/v2"
  ],
  "id": "urn:uuid:58172aac-d8ba-11ed-83dd-0b3aef56cc33",
  "type": [
    "VerifiableCredential",
    "AlumniCredential"
  ],
  "name": "Alumni Credential",
  "description": "A minimum viable example of an Alumni Credential.",
  "issuer": "https://vc.example/issuers/5678",
  "validFrom": "2023-01-01T00:00:00Z",
  "credentialSubject": {
    "id": "did:example:abcdefgh",
    "alumniOf": "The School of Examples"
  },
  "proof": {
    "type": "DataIntegrityProof",
    "cryptosuite": "eddsa-jcs-2022",
    "created": "2023-02-24T23:36:38Z",
    "verificationMethod": "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2#z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2",
    "proofPurpose": "assertionMethod",
    "@context": [
      "https://www.w3.org/ns/credentials/v2",
      "https://www.w3.org/ns/credentials/examples/v2"
    ],
    "proofValue": "z2HnFSSPPBzR36zdDgK8PbEHeXbR56YF24jwMpt3R1eHXQzJDMWS93FCzpvJpwTWd3GAVFuUfjoJdcnTMuVor51aX"
  }
}"#;

/// The key the W3C's proof names.
pub(crate) const METHOD_ID: &str = "did:key:z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2#z6MkrJVnaZkeFzdQyMZu1cgjg7k1pZZ6pvBQ7XJPt4swbTQ2";

/// The hash of the W3C's proof options, then of its document.
pub(crate) const COMBINED: &str = "66ab154f5c2890a140cb8388a22a160454f80575f6eae09e5a097cabe539a1db59b7cb6251b8991add1ce0bc83107e3db9dbbab5bd2c28f687db1a03abc92f19";

/// The W3C's signature.
pub(crate) const SIGNATURE_HEX: &str = "407cd12654b33d718ecbb99179a1506daaa849450bf3fc523cce3e1c96f8b80351da3f253d725c6f00b07c9e5448d50b3ef78012b9ab54255116d069c6dd2808";

const KEY_ID: &str = "https://signer.example/keys#z6Mkkey";

const SIGNATURE: [u8; SIGNATURE_LENGTH] = [7; SIGNATURE_LENGTH];

fn made() -> Timestamp {
    "2023-02-24T23:36:38.250Z".parse().unwrap()
}

pub(crate) fn options(method: &str) -> Options<'_> {
    Options {
        created: Some(made()),
        ..Options::new(method, "assertionMethod")
    }
}

fn limits() -> Limits {
    Limits::default()
}

/// The proof of `document` by [`KEY_ID`], with [`SIGNATURE`] in it.
fn proved(document: &str) -> String {
    unproved(document, &options(KEY_ID), limits())
        .unwrap()
        .proved(&SIGNATURE)
}

const EVENT: &str = r#"{"@context":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"],"identity":"example.com/thing/v1.0.0","version":"1.0.0"}"#;

#[test]
fn the_w3c_s_document_is_proved_over_the_bytes_the_w3c_signs() {
    let ready = unproved(UNSIGNED, &options(METHOD_ID), limits()).unwrap();
    assert_eq!(ready.message(), unhex(COMBINED).unwrap());
    let proved = ready.proved(&unhex(SIGNATURE_HEX).unwrap());
    let shown = shown(&proved, limits()).unwrap();
    assert_eq!(shown.message(), unhex(COMBINED).unwrap());
    assert_eq!(shown.signature(), unhex(SIGNATURE_HEX).unwrap());
    assert!(proved.contains(
        r#""proofValue":"z2HnFSSPPBzR36zdDgK8PbEHeXbR56YF24jwMpt3R1eHXQzJDMWS93FCzpvJpwTWd3GAVFuUfjoJdcnTMuVor51aX"}"#
    ));
}

#[test]
fn the_w3c_s_proof_is_read_as_what_it_names_and_the_bytes_it_signs() {
    let shown = shown(SIGNED, limits()).unwrap();
    assert_eq!(shown.message(), unhex(COMBINED).unwrap());
    assert_eq!(shown.signature(), unhex(SIGNATURE_HEX).unwrap());
    assert_eq!(shown.method(), METHOD_ID);
    assert_eq!(shown.purpose(), "assertionMethod");
    assert_eq!(shown.created(), Some("2023-02-24T23:36:38Z"));
    assert_eq!(shown.expires(), None);
    assert_eq!(shown.option("cryptosuite"), Some(CRYPTOSUITE));
    assert_eq!(shown.option("proofValue"), None);
    assert_eq!(shown.option("@context"), None);
    assert_eq!(shown.option("domain"), None);
}

#[test]
fn the_message_is_the_hash_of_the_options_with_the_document_s_context_then_of_the_document() {
    let ready = unproved(EVENT, &options(KEY_ID), limits()).unwrap();
    let options = format!(
        r#"{{"@context":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"],"created":"2023-02-24T23:36:38Z","cryptosuite":"eddsa-jcs-2022","proofPurpose":"assertionMethod","type":"DataIntegrityProof","verificationMethod":"{KEY_ID}"}}"#
    );
    let expected = [Sha256::digest(options), Sha256::digest(EVENT)].concat();
    assert_eq!(ready.message(), expected);
    assert_eq!(ready.message().len(), 2 * 32);
}

#[test]
fn a_proved_document_carries_the_proof_with_its_context_and_its_signature_in_base58btc() {
    let written = multibase::encode(&SIGNATURE);
    // The document's keys are in order, so the proof goes where its own
    // belongs in it.
    assert_eq!(
        proved(EVENT),
        format!(
            r#"{{"@context":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"],"identity":"example.com/thing/v1.0.0","proof":{{"type":"DataIntegrityProof","cryptosuite":"eddsa-jcs-2022","created":"2023-02-24T23:36:38Z","verificationMethod":"{KEY_ID}","proofPurpose":"assertionMethod","@context":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"],"proofValue":"{written}"}},"version":"1.0.0"}}"#
        )
    );
    // The context is copied without the document's layout of it.
    assert!(
        proved("{\"@context\": [\n  \"https://a.example\"\n]}").contains(
            r#""proofPurpose":"assertionMethod","@context":["https://a.example"],"proofValue""#
        )
    );
    assert_eq!(
        proved("{\n  \"n\": 1.5\n}\n"),
        format!(
            "{{\n  \"n\": 1.5,\n  \"proof\": {{\"type\":\"DataIntegrityProof\",\"cryptosuite\":\"eddsa-jcs-2022\",\"created\":\"2023-02-24T23:36:38Z\",\"verificationMethod\":\"{KEY_ID}\",\"proofPurpose\":\"assertionMethod\",\"proofValue\":\"{written}\"}}\n}}\n"
        )
    );
}

#[test]
fn the_proof_alone_is_what_the_proved_document_carries() {
    for document in [
        EVENT,
        r#"{"a":1}"#,
        "{\"@context\": \"https://a.example\", \"proof\": 1}",
    ] {
        let ready = unproved(document, &options(KEY_ID), limits()).unwrap();
        let proof = ready.proof(&SIGNATURE);
        let proved = ready.proved(&SIGNATURE);
        let read = parse(&proved, &lunarlight_json::Options::new()).unwrap();
        let carried = read.root().get(Step::Key(PROOF)).unwrap();
        assert_eq!(proof.to_json(), carried.raw(), "{document}");
    }
}

#[test]
fn the_proof_alone_names_its_options_its_context_and_its_value() {
    let options = Options {
        others: &[("domain", "receiver.example")],
        ..options(KEY_ID)
    };
    let proof = unproved(EVENT, &options, limits())
        .unwrap()
        .proof(&SIGNATURE);
    assert_eq!(
        proof.options().collect::<Vec<_>>(),
        [
            ("type", "DataIntegrityProof"),
            ("cryptosuite", "eddsa-jcs-2022"),
            ("created", "2023-02-24T23:36:38Z"),
            ("verificationMethod", KEY_ID),
            ("proofPurpose", "assertionMethod"),
            ("domain", "receiver.example"),
        ]
    );
    assert_eq!(
        proof.context(),
        Some(r#"["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"]"#)
    );
    assert_eq!(proof.value(), multibase::encode(&SIGNATURE));
    let bare = unproved(r#"{"a":1}"#, &options, limits())
        .unwrap()
        .proof(&SIGNATURE);
    assert_eq!(bare.context(), None);
}

#[cfg(feature = "serde")]
#[test]
fn the_proof_alone_is_handed_over_as_serde_json_reads_it_in_the_document() {
    for document in [
        EVENT,
        r#"{"a":1}"#,
        r#"{"@context": {"b": [1, 2.5, null]}}"#,
    ] {
        let ready = unproved(document, &options(KEY_ID), limits()).unwrap();
        let proved: serde_json::Value = serde_json::from_str(&ready.proved(&SIGNATURE)).unwrap();
        assert_eq!(
            ready.proof(&SIGNATURE).to_serde(),
            proved[PROOF],
            "{document}"
        );
    }
}

#[test]
fn every_option_is_written_and_signed_and_read_back() {
    let options = Options {
        created: Some(made()),
        expires: Some("2023-02-25T00:00:00Z".parse().unwrap()),
        others: &[
            ("domain", "receiver.example"),
            ("challenge", "a \"quoted\" one"),
        ],
        ..Options::new(KEY_ID, "authentication")
    };
    let ready = unproved(r#"{"a":1}"#, &options, limits()).unwrap();
    let proved = ready.proved(&SIGNATURE);
    assert_eq!(
        proved,
        format!(
            r#"{{"a":1,"proof":{{"type":"DataIntegrityProof","cryptosuite":"eddsa-jcs-2022","created":"2023-02-24T23:36:38Z","expires":"2023-02-25T00:00:00Z","verificationMethod":"{KEY_ID}","proofPurpose":"authentication","domain":"receiver.example","challenge":"a \"quoted\" one","proofValue":"{}"}}}}"#,
            multibase::encode(&SIGNATURE)
        )
    );
    let shown = shown(&proved, limits()).unwrap();
    assert_eq!(shown.message(), ready.message());
    assert_eq!(shown.signature(), SIGNATURE);
    assert_eq!(shown.method(), KEY_ID);
    assert_eq!(shown.purpose(), "authentication");
    assert_eq!(shown.created(), Some("2023-02-24T23:36:38Z"));
    assert_eq!(shown.expires(), Some("2023-02-25T00:00:00Z"));
    assert_eq!(shown.option("domain"), Some("receiver.example"));
    assert_eq!(shown.option("challenge"), Some("a \"quoted\" one"));
    // A proof without a time says none, and signs other bytes.
    let undated = unproved(
        r#"{"a":1}"#,
        &Options::new(KEY_ID, "authentication"),
        limits(),
    );
    let undated = undated.unwrap();
    assert_ne!(undated.message(), ready.message());
    let read = super::shown(&undated.proved(&SIGNATURE), limits()).unwrap();
    assert_eq!((read.created(), read.expires()), (None, None));
}

#[test]
fn an_option_naming_a_member_the_proof_writes_is_refused() {
    for name in RESERVED {
        let others = [("domain", "d"), (name, "x")];
        let options = Options {
            others: &others,
            ..Options::new(KEY_ID, "assertionMethod")
        };
        assert_eq!(
            unproved(r#"{"a":1}"#, &options, limits()),
            Err(ProofError::Reserved {
                name: name.to_owned()
            })
        );
    }
    // An option named twice has no canonical form.
    let options = Options {
        others: &[("domain", "a"), ("domain", "b")],
        ..Options::new(KEY_ID, "assertionMethod")
    };
    assert_eq!(
        unproved(r#"{"a":1}"#, &options, limits()),
        Err(ProofError::Uncanonical(Kind::Repeated))
    );
}

#[test]
fn a_shown_proof_names_the_same_message_it_was_made_over() {
    for document in [EVENT, r#"{ "identity": "x", "n": 1.5 }"#, "{}"] {
        let ready = unproved(document, &options(KEY_ID), limits()).unwrap();
        let shown = shown(&ready.proved(&SIGNATURE), limits()).unwrap();
        assert_eq!(shown.message(), ready.message(), "{document}");
        assert_eq!(shown.signature(), SIGNATURE);
    }
}

#[test]
fn proving_again_replaces_the_proof_the_document_carried() {
    let first = unproved(EVENT, &options(KEY_ID), limits()).unwrap();
    let once = first.proved(&SIGNATURE);
    let again = unproved(&once, &options(KEY_ID), limits()).unwrap();
    assert_eq!(again.message(), first.message());
    assert_eq!(again.proved(&SIGNATURE), once);
    // Whatever the proof was, and however its key is spelled.
    let other = r#"{"proof":[1,2],"a":1}"#;
    let replaced = unproved(other, &options(KEY_ID), limits()).unwrap();
    assert_eq!(
        replaced.message(),
        unproved(r#"{"a":1}"#, &options(KEY_ID), limits())
            .unwrap()
            .message()
    );
    let replaced = replaced.proved(&SIGNATURE);
    assert!(replaced.starts_with(r#"{"proof":{"type""#), "{replaced}");
    assert!(replaced.ends_with(r#""},"a":1}"#), "{replaced}");
}

#[test]
fn a_document_with_two_proofs_is_neither_proved_nor_read() {
    let twice = r#"{"proof":1,"a":1,"proof":2}"#;
    let repeated = ProofError::Uncanonical(Kind::Repeated);
    assert_eq!(
        unproved(twice, &options(KEY_ID), limits()),
        Err(repeated.clone())
    );
    assert_eq!(shown(twice, limits()), Err(repeated));
}

/// `document` with the member `name` of its proof set to `value`, or
/// taken out.
fn changed(document: &str, name: &str, value: Option<&str>) -> String {
    let read = parse(document, &lunarlight_json::Options::new()).unwrap();
    let path = [Step::Key(PROOF), Step::Key(name)];
    let edits = match value {
        Some(value) => {
            let value = parse(value, &lunarlight_json::Options::new()).unwrap();
            let mut edits = lunarlight_json::Edits::new();
            if let Some(held) = read.find(&path) {
                edits.replace(held.span(), value.text());
            } else {
                let end = read
                    .find(&[Step::Key(PROOF)])
                    .unwrap()
                    .span()
                    .end
                    .saturating_sub(1);
                edits.replace(end..end, format!(",\"{name}\":{}", value.text()));
            }
            edits
        }
        None => read.remove(&path).unwrap(),
    };
    edits.apply(document).unwrap()
}

#[test]
fn a_proof_naming_the_start_of_the_document_s_context_is_checked_over_that_start() {
    let start = r#"{"@context":["https://www.w3.org/ns/credentials/v2"],"identity":"x","same":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"]}"#;
    let ready = unproved(start, &options(KEY_ID), limits()).unwrap();
    // Whoever passed it on added a context of its own to the document's.
    let passed_on = changed(
        &ready.proved(&SIGNATURE),
        "@context",
        Some(r#"["https://www.w3.org/ns/credentials/v2"]"#),
    )
    .replacen(
        r#"{"@context":["https://www.w3.org/ns/credentials/v2"],"#,
        r#"{"@context":["https://www.w3.org/ns/credentials/v2","https://signer.example/ns"],"#,
        1,
    );
    assert!(passed_on.contains(r#"/ns"],"identity""#), "{passed_on}");
    let shown = shown(&passed_on, limits()).unwrap();
    assert_eq!(shown.message(), ready.message());
    // A context that is one value is a list of itself.
    for (held, named) in [
        (r#""https://a.example""#, r#""https://a.example""#),
        (r#"["https://a.example",{"b":1}]"#, r#""https://a.example""#),
        (r#""https://a.example""#, r#"["https://a.example"]"#),
        (r#"[{"b":1,"a":2}]"#, r#"{"a":2,"b":1}"#),
    ] {
        let document = format!(r#"{{"@context":{held},"a":1}}"#);
        let plain = format!(r#"{{"@context":{named},"a":1}}"#);
        let ready = unproved(&plain, &options(KEY_ID), limits()).unwrap();
        let proof = changed(&ready.proved(&SIGNATURE), "@context", Some(named));
        let shown = super::shown(&proof.replacen(named, held, 1), limits());
        assert_eq!(
            shown.map(|shown| shown.message().to_vec()),
            Ok(ready.message().to_vec()),
            "{document}"
        );
    }
}

#[test]
fn a_proof_whose_context_the_document_does_not_start_with_is_refused() {
    let proof = format!(
        r#"{{"@context":["https://www.w3.org/ns/credentials/v2","https://b.example"],"type":"DataIntegrityProof","cryptosuite":"eddsa-jcs-2022","verificationMethod":"k","proofPurpose":"assertionMethod","proofValue":"{}"}}"#,
        multibase::encode(&SIGNATURE)
    );
    for held in [
        Some(r#"["https://other.example"]"#),
        Some(r#"["https://www.w3.org/ns/credentials/v2"]"#),
        Some(r#"["https://b.example","https://www.w3.org/ns/credentials/v2"]"#),
        Some(r#""https://www.w3.org/ns/credentials/v2""#),
        None,
    ] {
        let context = held.map_or(String::new(), |held| format!(r#""@context":{held},"#));
        let document = format!(r#"{{{context}"identity":"x","proof":{proof}}}"#);
        assert_eq!(
            shown(&document, limits()),
            Err(ProofError::Context),
            "{held:?}"
        );
    }
    // A context with no canonical form is neither the start nor not.
    let inexact = proof.replace(r#""https://b.example""#, "9007199254740993");
    let document = format!(r#"{{"@context":[],"proof":{inexact}}}"#);
    assert_eq!(
        shown(&document, limits()),
        Err(ProofError::Uncanonical(Kind::Inexact))
    );
    let document = format!(r#"{{"@context":[{{"a":1,"a":2}}],"proof":{proof}}}"#);
    assert_eq!(
        shown(&document, limits()),
        Err(ProofError::Uncanonical(Kind::Repeated))
    );
}

#[test]
fn a_proof_without_a_context_is_checked_over_the_document_as_it_is() {
    let document = r#"{"@context":["https://a.example"],"a":1}"#;
    let ready = unproved(document, &options(KEY_ID), limits()).unwrap();
    let stripped = changed(&ready.proved(&SIGNATURE), "@context", None);
    let shown = shown(&stripped, limits()).unwrap();
    // The options were signed with the context, and are read without it.
    assert_ne!(shown.message(), ready.message());
    assert_eq!(shown.message().get(32..), ready.message().get(32..));
}

#[test]
fn a_proof_of_another_shape_is_refused_by_what_is_wrong() {
    let good = proved(r#"{"identity":"x"}"#);
    let written = |bytes: &[u8]| format!("\"{}\"", multibase::encode(bytes));
    for (document, refused) in [
        ("[1]".to_owned(), ProofError::NotAnObject),
        ("7".to_owned(), ProofError::NotAnObject),
        (r#"{"identity":"x"}"#.to_owned(), ProofError::Unproved),
        (
            good.replace(r#""proof":{"#, r#""proof":[{"#)
                .replace("}}", "}]}"),
            ProofError::Shape(Shape::NotOneObject),
        ),
        (
            changed(&good, "type", Some(r#""Ed25519Signature2020""#)),
            ProofError::Shape(Shape::Type),
        ),
        (changed(&good, "type", None), ProofError::Shape(Shape::Type)),
        (
            changed(&good, "cryptosuite", Some(r#""eddsa-rdfc-2022""#)),
            ProofError::Shape(Shape::Cryptosuite),
        ),
        (
            changed(&good, "cryptosuite", None),
            ProofError::Shape(Shape::Cryptosuite),
        ),
        (
            changed(&good, "cryptosuite", Some("7")),
            ProofError::Shape(Shape::Cryptosuite),
        ),
        (
            changed(&good, "proofValue", None),
            ProofError::Shape(Shape::Value),
        ),
        (
            changed(&good, "proofValue", Some("7")),
            ProofError::Shape(Shape::Value),
        ),
        (
            changed(&good, "proofValue", Some(r#""uSGVsbG8""#)),
            ProofError::Shape(Shape::Value),
        ),
        (
            changed(&good, "proofValue", Some(&written(&[7; 63]))),
            ProofError::Shape(Shape::Value),
        ),
        (
            changed(&good, "proofValue", Some(&written(&[7; 65]))),
            ProofError::Shape(Shape::Value),
        ),
        (
            changed(&good, "verificationMethod", None),
            ProofError::Shape(Shape::Method),
        ),
        (
            changed(&good, "verificationMethod", Some("[]")),
            ProofError::Shape(Shape::Method),
        ),
        (
            changed(&good, "proofPurpose", None),
            ProofError::Shape(Shape::Purpose),
        ),
        (
            changed(&good, "proofPurpose", Some("null")),
            ProofError::Shape(Shape::Purpose),
        ),
        (
            changed(&good, "created", Some("1")),
            ProofError::Shape(Shape::Time),
        ),
        (
            changed(&good, "expires", Some("1")),
            ProofError::Shape(Shape::Time),
        ),
        (
            good.replace(r#"{"identity":"x""#, r#"{"n":9007199254740993"#),
            ProofError::Uncanonical(Kind::Inexact),
        ),
        (
            changed(&good, "n", Some("1e400")),
            ProofError::Uncanonical(Kind::Overflow),
        ),
        (
            good.replace(r#""type":"#, r#""created":"x","type":"#),
            ProofError::Uncanonical(Kind::Repeated),
        ),
        ("{".to_owned(), ProofError::Unreadable(Kind::End)),
    ] {
        assert_eq!(shown(&document, limits()), Err(refused), "{document}");
    }
    // A proof without a time is one, and so is one with a member no one
    // knows.
    assert!(shown(&changed(&good, "created", None), limits()).is_ok());
    assert!(shown(&changed(&good, "extra", Some("[1]")), limits()).is_ok());
}

#[test]
fn a_document_that_cannot_be_proved_says_why() {
    let prove = |document: &str, limits| unproved(document, &options(KEY_ID), limits);
    assert_eq!(prove(r#""text""#, limits()), Err(ProofError::NotAnObject));
    assert_eq!(
        prove("{\"a\":", limits()),
        Err(ProofError::Unreadable(Kind::End))
    );
    assert_eq!(
        prove(r#"{"n":18446744073709551615}"#, limits()),
        Err(ProofError::Uncanonical(Kind::Inexact))
    );
    assert_eq!(
        prove(r#"{"a":1,"a":2}"#, limits()),
        Err(ProofError::Uncanonical(Kind::Repeated))
    );
    // The context is written into the proof canonically, or not at all.
    assert_eq!(
        prove(r#"{"@context":[1e400]}"#, limits()),
        Err(ProofError::Uncanonical(Kind::Overflow))
    );
}

#[test]
fn a_document_is_read_and_proved_within_the_caller_s_limits() {
    let document = r#"{"a":[[1]]}"#;
    let within = |bytes, depth| Limits::default().bytes(bytes).depth(depth);
    assert_eq!(
        unproved(document, &options(KEY_ID), within(document.len() - 1, 8)),
        Err(ProofError::Unreadable(Kind::TooLarge {
            most: document.len() - 1
        }))
    );
    assert_eq!(
        unproved(document, &options(KEY_ID), within(4096, 2)),
        Err(ProofError::Unreadable(Kind::TooDeep { most: 2 }))
    );
    // The proof's options are read within them too, and so is the
    // document with its proof in place.
    assert_eq!(
        unproved(document, &options(KEY_ID), within(document.len(), 8)),
        Err(ProofError::Unreadable(Kind::TooLarge {
            most: document.len()
        }))
    );
    let long = format!(r#"{{"a":"{}"}}"#, "x".repeat(400));
    assert_eq!(
        unproved(&long, &options(KEY_ID), within(long.len() + 4, 8)),
        Err(ProofError::Unreadable(Kind::TooLarge {
            most: long.len() + 4
        }))
    );
    assert!(unproved(document, &options(KEY_ID), within(4096, 3)).is_ok());
    let proved = proved(document);
    assert_eq!(
        shown(&proved, within(proved.len() - 1, 8)),
        Err(ProofError::Unreadable(Kind::TooLarge {
            most: proved.len() - 1
        }))
    );
    assert!(shown(&proved, within(proved.len(), 3)).is_ok());
}

#[test]
fn a_proof_meets_a_purpose_and_a_time() {
    let at = |text: &str| StoppedClock::at(text.parse().unwrap());
    let demands = Demands::new("assertionMethod");
    assert_eq!(
        demands,
        Demands {
            purpose: "assertionMethod",
            created: false,
            skew: SignedDuration::from_secs(60),
        }
    );
    let options = Options {
        expires: Some("2023-02-24T23:40:00Z".parse().unwrap()),
        ..options(KEY_ID)
    };
    let dated = unproved("{}", &options, limits())
        .unwrap()
        .proved(&SIGNATURE);
    let dated = shown(&dated, limits()).unwrap();
    for (now, met) in [
        ("2023-02-24T23:35:37Z", Err(ProofError::Early)),
        ("2023-02-24T23:35:38Z", Ok(())),
        ("2023-02-24T23:36:38Z", Ok(())),
        ("2023-02-24T23:41:00Z", Ok(())),
        ("2023-02-24T23:41:01Z", Err(ProofError::Expired)),
    ] {
        assert_eq!(dated.meets(&demands, &at(now)).map(drop), met, "{now}");
    }
    let now = at("2023-02-24T23:36:38Z");
    assert_eq!(
        dated.meets(&Demands::new("authentication"), &now).map(drop),
        Err(ProofError::Purpose)
    );
    let exact = Demands {
        skew: SignedDuration::ZERO,
        created: true,
        ..demands
    };
    assert_eq!(
        dated
            .meets(&exact, &at("2023-02-24T23:36:38Z"))
            .map(|met| met.shown() == &dated),
        Ok(true)
    );
    assert_eq!(
        dated.meets(&exact, &at("2023-02-24T23:36:37Z")).map(drop),
        Err(ProofError::Early)
    );
    assert_eq!(
        dated.meets(&exact, &at("2023-02-24T23:40:00Z")).map(drop),
        Ok(())
    );
    assert_eq!(
        dated.meets(&exact, &at("2023-02-24T23:40:01Z")).map(drop),
        Err(ProofError::Expired)
    );
    // A proof that says no time meets any, unless one is demanded.
    let undated = unproved("{}", &Options::new(KEY_ID, "assertionMethod"), limits());
    let undated = undated.unwrap().proved(&SIGNATURE);
    let read = shown(&undated, limits()).unwrap();
    assert_eq!(read.meets(&demands, &now).map(drop), Ok(()));
    assert_eq!(read.meets(&exact, &now).map(drop), Err(ProofError::Undated));
    // A time that is none is refused, whichever it is.
    for name in ["created", "expires"] {
        let unreadable = changed(&undated, name, Some(r#""yesterday""#));
        let read = shown(&unreadable, limits()).unwrap();
        assert_eq!(
            read.meets(&demands, &now).map(drop),
            Err(ProofError::Undated),
            "{name}"
        );
    }
}

#[test]
fn every_refusal_has_a_name_and_reads_as_a_sentence() {
    for (refused, name, text) in [
        (
            ProofError::Unreadable(Kind::End),
            "unreadable",
            format!("the document cannot be read: {}", Kind::End),
        ),
        (
            ProofError::NotAnObject,
            "not_an_object",
            "only a JSON object carries a proof".to_owned(),
        ),
        (
            ProofError::Unproved,
            "unproved",
            "the document carries no proof".to_owned(),
        ),
        (
            ProofError::Shape(Shape::NotOneObject),
            "not_one_object",
            "the proof is not an eddsa-jcs-2022 proof: it is not one object".to_owned(),
        ),
        (
            ProofError::Shape(Shape::Type),
            "proof_type",
            "the proof is not an eddsa-jcs-2022 proof: its type is not DataIntegrityProof"
                .to_owned(),
        ),
        (
            ProofError::Shape(Shape::Cryptosuite),
            "cryptosuite",
            "the proof is not an eddsa-jcs-2022 proof: its cryptosuite is another one".to_owned(),
        ),
        (
            ProofError::Shape(Shape::Value),
            "proof_value",
            "the proof is not an eddsa-jcs-2022 proof: its proofValue is not an Ed25519 signature in base58btc".to_owned(),
        ),
        (
            ProofError::Shape(Shape::Method),
            "no_method",
            "the proof is not an eddsa-jcs-2022 proof: it names no verification method".to_owned(),
        ),
        (
            ProofError::Shape(Shape::Purpose),
            "no_purpose",
            "the proof is not an eddsa-jcs-2022 proof: it names no purpose".to_owned(),
        ),
        (
            ProofError::Shape(Shape::Time),
            "time",
            "the proof is not an eddsa-jcs-2022 proof: its created or its expires is not a string"
                .to_owned(),
        ),
        (
            ProofError::Context,
            "context",
            "the proof's @context is not the start of the document's".to_owned(),
        ),
        (
            ProofError::Uncanonical(Kind::Inexact),
            "uncanonical",
            format!("the document has no canonical form: {}", Kind::Inexact),
        ),
        (
            ProofError::Reserved {
                name: "type".to_owned(),
            },
            "reserved",
            "the proof writes type itself, so no option may name it".to_owned(),
        ),
        (
            ProofError::Purpose,
            "purpose",
            "the proof is for another purpose".to_owned(),
        ),
        (
            ProofError::Undated,
            "undated",
            "the proof does not say when it was made".to_owned(),
        ),
        (
            ProofError::Early,
            "early",
            "the proof was made later than now".to_owned(),
        ),
        (
            ProofError::Expired,
            "expired",
            "the proof has expired".to_owned(),
        ),
    ] {
        assert_eq!(refused.kind(), name);
        assert_eq!(refused.to_string(), text);
    }
}
