//! Bundles that were published, checked as they are, and with each part
//! that is signed changed in turn. `fixtures/README.md` says where each is
//! from.

#[cfg(test)]
mod published {
    use jiff::Timestamp;
    use lunarlight_crypto::x509::ChainError;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_encoding::{decode_base64, encode_base64};
    use lunarlight_sigstore::{
        Artifact, Bundle, Check, Claim, Error, Expected, Kind, Rule, SubjectKind, TimeSource,
        TrustedRoot, Verified,
    };
    use lunarlight_testkit::answered;
    use serde_json::{Value, json};

    const ARTIFACT: &[u8] = include_bytes!("fixtures/artifact.txt");
    const PUBLIC: &str = include_str!("fixtures/public-good.root.json");
    const PRIVATE: &str = include_str!("fixtures/private.root.json");
    const P256: &str = include_str!("fixtures/message-p256.sigstore.json");
    const DSSE: &str = include_str!("fixtures/provenance-dsse.sigstore.json");
    const REKOR_V2: &str = include_str!("fixtures/provenance-rekor-v2.sigstore.json");
    const PACKAGE: &str = include_str!("fixtures/provenance-intoto.sigstore.json");
    const UNLOGGED: &str = include_str!("fixtures/provenance-private.sigstore.json");

    const GOOGLE: &str = "https://accounts.google.com";
    const ACTIONS: &str = "https://token.actions.githubusercontent.com";
    const SERVICE: &str = "untrusted-sa@sigstore-conformance.iam.gserviceaccount.com";
    const FILE: &str = "sha256:a0cfc71271d6e278e57cd332ff957c3f7043fdda354c4cbb190a30d56efa01bf";

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn now() -> Timestamp {
        at("2027-01-01T00:00:00Z")
    }

    fn expected(issuer: &str, subject: &str) -> Expected {
        Expected::new(Rule::exactly(issuer), Rule::exactly(subject))
    }

    fn message(bundle: &[u8]) -> Result<Verified, Error> {
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let expected = expected(GOOGLE, SERVICE);
        let check = Check::new(&root, &expected, now());
        let bundle = Bundle::from_json(bundle)?;
        answered(check.message(&RustCrypto::verifying(), &bundle, ARTIFACT)).unwrap()
    }

    #[test]
    fn a_file_signed_on_each_kind_of_key_was_signed_by_who_it_says() {
        for (bundle, signed) in [
            (P256, "2026-05-26T14:22:01Z"),
            (
                include_str!("fixtures/message-p384.sigstore.json"),
                "2026-05-26T14:22:03Z",
            ),
            (
                include_str!("fixtures/message-rsa.sigstore.json"),
                "2026-05-26T14:21:55Z",
            ),
        ] {
            let verified = message(bundle.as_bytes()).unwrap();
            assert_eq!(verified.identity().issuer(), GOOGLE);
            assert_eq!(verified.identity().subject(), SERVICE);
            assert_eq!(verified.identity().subject_kind(), SubjectKind::Address);
            assert_eq!(verified.times(), [at(signed)]);
        }
    }

    #[test]
    fn a_key_on_p521_is_refused_and_not_passed_over() {
        let bundle = include_str!("fixtures/message-p521.sigstore.json");
        let refused = message(bundle.as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Certificate);
    }

    #[test]
    fn a_builds_provenance_says_what_built_the_artifact() {
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let npm = "sha512:46d4e2f74c4877316640000a6fdf8a8b59f1e0847667973e9859f774dd31b8f1e0937813b777fb66a2ac67d50540fe34640966eee9fc2ccca387082b4c85cd3c";
        let builder = "https://github.com/loosebazooka/aa-test/.github/workflows/provenance.yaml@refs/heads/main";
        for (bundle, expected, artifact, built_by) in [
            (DSSE, expected(ACTIONS, builder), FILE, builder),
            (REKOR_V2, expected(GOOGLE, SERVICE), FILE, builder),
            (
                PACKAGE,
                Expected::new(
                    Rule::exactly(ACTIONS),
                    Rule::like("https://github.com/sigstore/*/.github/workflows/release.yml@refs/heads/main").unwrap(),
                )
                .claiming(
                    Claim::SourceRepositoryUri,
                    Rule::exactly("https://github.com/sigstore/sigstore-js"),
                ),
                npm,
                "https://github.com/actions/runner/github-hosted",
            ),
        ] {
            let bundle = Bundle::from_json(bundle.as_bytes()).unwrap();
            let check = Check::new(&root, &expected, now());
            let artifact = Artifact::digested(artifact).unwrap();
            let attested =
                answered(check.statement(&RustCrypto::verifying(), &bundle, &artifact));
            let attested = attested.unwrap().unwrap();
            assert_eq!(attested.verified().times().len(), 1);
            let provenance = attested.statement().provenance().unwrap();
            assert_eq!(provenance.builder(), built_by);
        }
    }

    #[test]
    fn a_private_instance_is_checked_without_the_logs_it_does_not_keep() {
        let root = TrustedRoot::from_json(PRIVATE.as_bytes()).unwrap();
        let expected = Expected::new(
            Rule::exactly(ACTIONS),
            Rule::like("https://github.com/neverendingsupport/slsa-attestations/.github/workflows/attest.yml@*").unwrap(),
        );
        let bundle = Bundle::from_json(UNLOGGED.as_bytes()).unwrap();
        let artifact = Artifact::digested(
            "sha256:138280fd3302b9706596621761945a1ae958f93a15e4372ddae4fc00a93b09a2",
        )
        .unwrap();
        let check = Check::new(&root, &expected, now());
        let read = |check: Check<'_>| {
            let attested = answered(check.statement(&RustCrypto::verifying(), &bundle, &artifact));
            attested.unwrap().map_err(|error| error.reason())
        };
        let attested = read(check.without_a_log().without_certificate_transparency()).unwrap();
        assert_eq!(attested.verified().times(), [at("2026-07-24T15:30:27Z")]);
        assert_eq!(read(check).unwrap_err(), Kind::NoEntry);
        assert_eq!(read(check.without_a_log()).unwrap_err(), Kind::Unlisted);
    }

    /// `json` with the last byte changed of the bytes the base64 at
    /// `pointer` writes.
    fn flipped(json: &str, pointer: &str) -> Vec<u8> {
        changed(json, pointer, |held| {
            let mut bytes = decode_base64(held.as_str().unwrap()).unwrap();
            *bytes.last_mut().unwrap() ^= 1;
            json!(encode_base64(&bytes))
        })
    }

    /// `json` with what `change` makes of the value at `pointer` there.
    fn changed(json: &str, pointer: &str, change: impl FnOnce(&Value) -> Value) -> Vec<u8> {
        let mut value: Value = serde_json::from_str(json).unwrap();
        let held = value.pointer_mut(pointer).unwrap();
        *held = change(held);
        serde_json::to_vec(&value).unwrap()
    }

    #[test]
    fn a_change_to_any_part_of_a_message_bundle_is_found() {
        const ENTRY: &str = "/verificationMaterial/tlogEntries/0";
        for (pointer, kind) in [
            ("/messageSignature/signature", Kind::Entry),
            ("/messageSignature/messageDigest/digest", Kind::Digest),
            ("/verificationMaterial/certificate/rawBytes", Kind::Chain),
        ] {
            let refused = message(&flipped(P256, pointer)).unwrap_err();
            assert_eq!(refused.reason(), kind, "{pointer}");
        }
        // The authority that was one then says why, not the one before it.
        let forged = flipped(P256, "/verificationMaterial/certificate/rawBytes");
        let refused = message(&forged).unwrap_err();
        assert_eq!(refused.chain_error(), Some(ChainError::Unsigned));
        for (pointer, kind) in [
            ("/logId/keyId", Kind::Log),
            ("/canonicalizedBody", Kind::Promise),
            ("/inclusionPromise/signedEntryTimestamp", Kind::Promise),
            ("/inclusionProof/hashes/0", Kind::Proof),
            ("/inclusionProof/rootHash", Kind::Proof),
        ] {
            let refused = message(&flipped(P256, &format!("{ENTRY}{pointer}"))).unwrap_err();
            assert_eq!(refused.reason(), kind, "{pointer}");
        }
        for (pointer, kind) in [
            ("/logIndex", Kind::Promise),
            ("/integratedTime", Kind::Promise),
            ("/inclusionProof/logIndex", Kind::Proof),
            ("/inclusionProof/treeSize", Kind::Proof),
            ("/inclusionProof/checkpoint/envelope", Kind::Checkpoint),
        ] {
            // The number, or the size the checkpoint says, one digit longer.
            let longer = changed(P256, &format!("{ENTRY}{pointer}"), |held| {
                let held = held.as_str().unwrap();
                let (first, rest) = held.split_once("\n\n").unwrap_or((held, ""));
                let grown = first.replacen(|digit: char| digit.is_ascii_digit(), "11", 1);
                json!(if rest.is_empty() {
                    grown
                } else {
                    format!("{grown}\n\n{rest}")
                })
            });
            let refused = message(&longer).unwrap_err();
            assert_eq!(refused.reason(), kind, "{pointer}");
        }
    }

    #[test]
    fn a_change_to_any_part_of_an_attestation_is_found() {
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let expected = expected(GOOGLE, SERVICE);
        let check = Check::new(&root, &expected, now());
        let artifact = Artifact::digested(FILE).unwrap();
        for (pointer, kind) in [
            ("/dsseEnvelope/payload", Kind::Entry),
            ("/dsseEnvelope/signatures/0/sig", Kind::Timestamp),
            (
                "/verificationMaterial/timestampVerificationData/rfc3161Timestamps/0/signedTimestamp",
                Kind::Timestamp,
            ),
            (
                "/verificationMaterial/tlogEntries/0/canonicalizedBody",
                Kind::Proof,
            ),
        ] {
            let bundle = Bundle::from_json(&flipped(REKOR_V2, pointer)).unwrap();
            let refused = answered(check.statement(&RustCrypto::verifying(), &bundle, &artifact));
            assert_eq!(refused.unwrap().unwrap_err().reason(), kind, "{pointer}");
        }
    }

    #[test]
    fn who_signed_in_place_of_another_is_told_where_they_did_sign() {
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let refused = |expected: &Expected, bundle: &[u8]| {
            let bundle = Bundle::from_json(bundle).unwrap();
            let check = Check::new(&root, expected, now());
            let held = answered(check.message(&RustCrypto::verifying(), &bundle, ARTIFACT));
            held.unwrap().unwrap_err()
        };
        let right = expected(GOOGLE, SERVICE);
        for (expected, kind) in [
            (expected(ACTIONS, SERVICE), Kind::Issuer),
            (expected(GOOGLE, "somebody@example.com"), Kind::Subject),
            (
                right.claiming(Claim::BuildTrigger, Rule::exactly("push")),
                Kind::Claim,
            ),
        ] {
            let error = refused(&expected, P256.as_bytes());
            assert_eq!(error.reason(), kind);
            let found = error.identity().unwrap();
            assert_eq!((found.issuer(), found.subject()), (GOOGLE, SERVICE));
            // Nothing is said of the claim asked after, rather than another.
            assert_eq!(found.claim(Claim::BuildTrigger), None);
            assert!(!error.to_string().contains(SERVICE));

            // Their certificate beside a signature they never made names
            // nobody, and the reason is the same.
            let forged = flipped(P256, "/messageSignature/signature");
            let error = refused(&expected, &forged);
            assert_eq!(error.reason(), kind);
            assert_eq!(error.identity(), None);
        }
    }

    #[test]
    fn who_attested_to_another_file_is_not_told() {
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let somebody = expected(GOOGLE, "somebody@example.com");
        let check = Check::new(&root, &somebody, now());
        let refused = |bundle: &[u8], artifact: &Artifact| {
            let bundle = Bundle::from_json(bundle).unwrap();
            let held = answered(check.statement(&RustCrypto::verifying(), &bundle, artifact));
            held.unwrap().unwrap_err()
        };
        let error = refused(REKOR_V2.as_bytes(), &Artifact::digested(FILE).unwrap());
        assert_eq!(error.reason(), Kind::Subject);
        assert_eq!(error.identity().unwrap().subject(), SERVICE);

        let another = Artifact::of(b"another file");
        let error = refused(REKOR_V2.as_bytes(), &another);
        assert_eq!(error.reason(), Kind::Artifact);
        assert_eq!(error.identity(), None);
        assert_eq!(error.to_string(), "what was signed is of another artifact");
    }

    #[test]
    fn a_check_holds_in_a_constant_what_counts() {
        const SOURCES: &[TimeSource] = &[TimeSource::Authority];
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let expected = expected(GOOGLE, SERVICE);
        let check = Check::new(&root, &expected, now()).timed_by(SOURCES);
        let bundle = Bundle::from_json(P256.as_bytes()).unwrap();
        let refused = answered(check.message(&RustCrypto::verifying(), &bundle, ARTIFACT));
        assert_eq!(refused.unwrap().unwrap_err().reason(), Kind::NoTime);
    }

    #[test]
    fn where_the_log_alone_says_when_each_entry_says_it() {
        const ENTRIES: &str = "/verificationMaterial/tlogEntries";
        let root = TrustedRoot::from_json(PUBLIC.as_bytes()).unwrap();
        let expected = expected(GOOGLE, SERVICE);
        let check = Check::new(&root, &expected, now());
        let times = |check: Check<'_>, bundle: &[u8]| {
            let bundle = Bundle::from_json(bundle).unwrap();
            let held = answered(check.message(&RustCrypto::verifying(), &bundle, ARTIFACT));
            held.unwrap()
                .map(|verified| verified.times().to_vec())
                .map_err(|error| error.reason())
        };
        let log = check.timed_by(&[TimeSource::Log]);
        let said = vec![at("2026-05-26T14:22:01Z")];
        assert_eq!(times(log, P256.as_bytes()), Ok(said.clone()));
        for silent_first in [true, false] {
            let bundle = changed(P256, ENTRIES, |held| {
                let entry = held[0].clone();
                let mut silent = entry.clone();
                silent.as_object_mut().unwrap().remove("inclusionPromise");
                if silent_first {
                    json!([silent, entry])
                } else {
                    json!([entry, silent])
                }
            });
            assert_eq!(times(check, &bundle), Ok(said.clone()));
            assert_eq!(times(log, &bundle), Err(Kind::NoTime));
        }
    }

    #[test]
    fn the_word_of_another_instance_is_not_taken() {
        let root = TrustedRoot::from_json(PRIVATE.as_bytes()).unwrap();
        let expected = expected(GOOGLE, SERVICE);
        let check = Check::new(&root, &expected, now());
        let bundle = Bundle::from_json(P256.as_bytes()).unwrap();
        let refused = answered(check.message(&RustCrypto::verifying(), &bundle, ARTIFACT));
        assert_eq!(refused.unwrap().unwrap_err().reason(), Kind::Log);
    }
}
