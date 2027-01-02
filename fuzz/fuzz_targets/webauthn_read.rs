//! `lunarlight_webauthn` reads any authenticator data, attestation object,
//! client data, response, ceremony, record and configuration, and checks
//! any registration and sign-in made of them, without ever stopping the
//! process.
//!
//! The verifier takes every signature, so a check goes as far as the bytes
//! let it. Authenticator data that reads holds what its flags say and
//! nothing after it; a record and a ceremony read back are written again as
//! themselves; a registration taken answers the passkey its data attests,
//! and a sign-in taken never lets the counter go down. An attestation object
//! is also checked by a relying party that takes every format, each chained
//! to section 16.1's root or to none, so that the bytes reach each format's
//! readers of certificates, a TPM's structures and an Android key's
//! description, also as statements of a compound one; one it takes in a
//! format of chains alone says what its chain reached.
//!
//! The same bytes are App Attest's: a configuration, a stored key that reads
//! back as itself, an attestation, whose key taken has the id asked for and
//! has signed nothing, and an assertion, whose key taken is the one given
//! with its counter gone up.
//!
//! They are also Android's key attestation's: a configuration, and a chain
//! of the fuzzer's certificates checked to `ROOT`, whose key taken is the
//! first certificate's, made for the one app taken at a level taken.
//!
//! And they are a list of models as it is kept, which reads back as itself,
//! and metadata of a service whose root is `ROOT`.

#![no_main]

use std::future::{Future, ready};

use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::x509::Certificate;
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_encoding::decode_base64;
use lunarlight_secret::SecretText;
use lunarlight_testkit::answered;
use lunarlight_webauthn::{
    Anchor, AndroidAttest, AppAttest, AppKey, Attestation, AuthenticationResponse,
    AuthenticatorData, Ceremony, CredentialRecord, KeyDescription, MOST_ID_BYTES, MetadataService,
    Models, Overdue, RegistrationResponse, RelyingParty, Revocation,
};

/// Why a ceremony that has not answered at once is a finding: nothing here
/// waits.
const WAITED: &str = "nothing here waits";

/// Section 16.2's passkey of Web Authentication Level 3, which is no
/// credential: a record of it, and the ceremonies of its examples.
const RECORD: &str = r#"{"aaguid":"8446ccb9-ab1d-b374-750b-2367ff6f3a1f","algorithm":-7,"attestation":"none","backup_eligible":true,"backup_state":true,"discoverable":null,"format":"none","id":"-R85HbTJsv3g6nAYnLo_tj9Xm6YSKzOtlP8-wzAIS-Q","key":"pQECAyYgASFYIK_voW-XypstI-uGzLZAmNINuQhWBi6yScM6m2cvJt9hIlggkwpWuHovymYzSwNFir-HlxfBLMaO1zKQry4mZHlrkiA","sign_count":0,"transports":[],"user":"dXNlcg","uv_initialized":false}"#;
const SIGNING_IN: &str = r#"{"allowed":[],"challenge":"OcDnUhQXulTUPo3JUXT0I97pvzzYBP9tZchXyav01Ag","issued":1800000000,"type":"authentication"}"#;
const REGISTERING: &str = r#"{"challenge":"AMMPt4UxxGTStncdq417YDwBFi8vpIa-pw8oOuVW4TA","issued":1800000000,"type":"registration","user":"dXNlcg"}"#;
const PARTY: &str = r#"{"id":"example.org","name":"Example","origins":["https://example.org"],"user_verification":"discouraged","formats":["none","packed"]}"#;
/// Section 16.1's root, the attestation CA of Web Authentication's
/// examples, which is no credential: DER, in base64 with its padding.
const ROOT: &str = "MIICBzCCAa2gAwIBAgIRAO1/kF2L0LQU0XhJExcKkLYwCgYIKoZIzj0EAwIwYjEeMBwGA1UEAwwVV2ViQXV0aG4gdGVzdCB2ZWN0b3JzMQwwCgYDVQQKDANXM0MxJTAjBgNVBAsMHEF1dGhlbnRpY2F0b3IgQXR0ZXN0YXRpb24gQ0ExCzAJBgNVBAYTAkFBMCAXDTI0MDEwMTAwMDAwMFoYDzMwMjQwMTAxMDAwMDAwWjBiMR4wHAYDVQQDDBVXZWJBdXRobiB0ZXN0IHZlY3RvcnMxDDAKBgNVBAoMA1czQzElMCMGA1UECwwcQXV0aGVudGljYXRvciBBdHRlc3RhdGlvbiBDQTELMAkGA1UEBhMCQUEwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAQyaTAOX/e2mQFfcM+AqHY79wW8LirwwbOc/3GLfDWIDKMPMZB42RsDOJoAb9/IodzYTt+gfTCqE0dKJIoNq1uqo0IwQDAPBgNVHRMBAf8EBTADAQH/MA4GA1UdDwEB/wQEAwIBBjAdBgNVHQ4EFgQURa/3FbDdeGdB/umW68FlR6OTGx4wCgYIKoZIzj0EAwIDSAAwRQIgSDBjtrsI3Mg9ozoCwR0vQiAxdok1VNE4xhSjaQhyTMgCIQD17yyRLUUAs+L1tZHQYiSR6fIg39H5c07EhLt+kIh2Yw==";

/// A relying party that takes every format, `compound` among them, its
/// chains checked to `ROOT`, or taken where they reach none.
fn every_format() -> String {
    let roots = ["packed", "tpm", "android-key", "fido-u2f", "apple"]
        .map(|format| format!(r#""{format}":["{ROOT}"]"#))
        .join(",");
    format!(
        r#"{{"id":"example.org","name":"Example","origins":["https://example.org"],"user_verification":"discouraged","formats":["none","packed","tpm","android-key","fido-u2f","apple","compound"],"roots":{{{roots}}},"unrooted":"allowed","keystore":"software"}}"#
    )
}

/// An App Attest check of either environment, its chains checked to
/// `ROOT`.
fn app_attest() -> String {
    format!(
        r#"{{"app_ids":["1234567890.com.example.myapp"],"environments":["production","development"],"roots":["{ROOT}"]}}"#
    )
}

/// An Android key attestation check of any security level, for one app,
/// its chains checked to `ROOT`.
fn android_attest() -> String {
    format!(
        r#"{{"apps":[{{"package":"com.example.app","signatures":["AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"]}}],"security_level":"software","roots":["{ROOT}"]}}"#
    )
}

/// A key App Attest's vectors attest, which has signed nothing: a public
/// key, no credential.
const APP_KEY: &str = r#"{"app_id":"1234567890.com.example.myapp","counter":0,"environment":"production","key":"BDcaE1AJtpCUlaNdIQUmayOQpzbsri_l1nMtR569UcDUA8H1y7CKT1JIijCL2UMz96-Sxdi5JXUFaTqH5wSQPzA","key_id":"PfeD87jt2gMZfo3olqbqveswLMu36ZEEvyusHFDVbXo"}"#;

const CREATE: &str = r#"{"type":"webauthn.create","challenge":"AMMPt4UxxGTStncdq417YDwBFi8vpIa-pw8oOuVW4TA","origin":"https://example.org"}"#;
const GET: &str = r#"{"type":"webauthn.get","challenge":"OcDnUhQXulTUPo3JUXT0I97pvzzYBP9tZchXyav01Ag","origin":"https://example.org"}"#;

/// A verifier that takes every signature.
struct Yes;

impl Verifier for Yes {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

#[derive(Debug, Arbitrary)]
struct Case {
    data: Vec<u8>,
    json: Vec<u8>,
    signature: Vec<u8>,
    handle: Option<Vec<u8>>,
    client: bool,
    every_format: bool,
}

fuzz_target!(|case: Case| {
    let read = AuthenticatorData::read(&case.data);
    if let Ok(data) = &read {
        assert!(case.data.len() >= 37);
        assert_eq!(data.rp_id_hash().len(), 32);
        if let Some(attested) = data.attested() {
            assert!(!attested.key().is_empty());
            assert!(attested.id().len() <= usize::from(u16::MAX));
        }
        if let Some(extensions) = data.extensions() {
            assert!(case.data.ends_with(extensions));
        }
    }

    let _ = RelyingParty::from_json(&case.json);
    let _ = RegistrationResponse::from_json(&case.json);
    let _ = AuthenticationResponse::from_json(&case.json);
    if let Ok(record) = CredentialRecord::from_json(&case.json) {
        let again = CredentialRecord::from_json(record.to_json().as_bytes());
        assert_eq!(again.as_ref(), Ok(&record));
    }
    if let Ok(ceremony) = Ceremony::from_json(&case.json) {
        let again = Ceremony::from_json(ceremony.to_json().as_bytes());
        assert_eq!(again.as_ref(), Ok(&ceremony));
    }

    let party = RelyingParty::from_json(PARTY.as_bytes()).expect("the party of the examples");
    let every_format =
        RelyingParty::from_json(every_format().as_bytes()).expect("the party of every format");
    let now = Timestamp::from_second(1_800_000_000).expect("a moment");
    // The fuzzer's bytes as an attestation object, and as the client data
    // where it asks, the id the one its data attests where it attests one.
    let id = read
        .ok()
        .and_then(|data| data.attested().map(|attested| attested.id().to_vec()))
        .unwrap_or_else(|| vec![1]);
    let client = if case.client {
        &case.json
    } else {
        CREATE.as_bytes()
    };
    let registering = Ceremony::from_json(REGISTERING.as_bytes()).expect("a ceremony");
    let response = RegistrationResponse::new(&id, client, &case.data);
    let registering_with = if case.every_format {
        &every_format
    } else {
        &party
    };
    match answered(registering_with.register(&Yes, &registering, &response, now)).expect(WAITED) {
        Ok(registered) => {
            assert!(registered.record().id().len() <= MOST_ID_BYTES);
            if registered.record().format().chained() {
                assert!(matches!(
                    registered.attestation(),
                    Attestation::Certified
                        | Attestation::CertifiedExpired
                        | Attestation::Uncertified
                ));
            }
            let written = registered.record().to_json();
            let again = CredentialRecord::from_json(written.as_bytes());
            assert_eq!(again.as_ref(), Ok(registered.record()));
        }
        Err(error) => assert!(!error.kind().is_empty()),
    }

    let record = CredentialRecord::from_json(RECORD.as_bytes()).expect("the record of 16.2");
    let signing_in = Ceremony::from_json(SIGNING_IN.as_bytes()).expect("a ceremony");
    let client = if case.client {
        &case.json
    } else {
        GET.as_bytes()
    };
    let response = AuthenticationResponse::new(
        record.id(),
        client,
        &case.data,
        &case.signature,
        case.handle.as_deref(),
    );
    if let Ok(signed_in) =
        answered(party.authenticate(&Yes, &signing_in, &response, &record, now)).expect(WAITED)
    {
        assert!(signed_in.record().sign_count() >= record.sign_count());
        assert_eq!(signed_in.record().id(), record.id());
        assert_eq!(signed_in.record().key(), record.key());
    }

    let _ = AppAttest::from_json(&case.json);
    if let Ok(key) = AppKey::from_json(&case.json) {
        let again = AppKey::from_json(key.to_json().as_bytes());
        assert_eq!(again.as_ref(), Ok(&key));
    }
    let check = AppAttest::from_json(app_attest().as_bytes()).expect("a check of App Attest");
    // The fuzzer's bytes as an attestation, the signature's bytes the key id
    // it names, and the client data's hash where it asks.
    let hash = if case.client {
        &case.json
    } else {
        CREATE.as_bytes()
    };
    let named = case.signature.as_slice();
    let attested = answered(check.attest(&Yes, Some(named), &case.data, hash, now));
    if let Ok(attested) = attested.expect(WAITED) {
        assert_eq!(attested.key().key_id()[..], case.signature[..]);
        assert_eq!(attested.key().counter(), 0);
        let again = AppKey::from_json(attested.key().to_json().as_bytes());
        assert_eq!(again.as_ref(), Ok(attested.key()));
        // The id the attestation says itself is the one the app named.
        let unnamed = answered(check.attest(&Yes, None, &case.data, hash, now));
        assert_eq!(unnamed.expect(WAITED).as_ref(), Ok(&attested));
    }
    let key = AppKey::from_json(APP_KEY.as_bytes()).expect("the key of the vectors");
    if let Ok(asserted) = answered(check.assert(&Yes, &key, &case.data, hash)).expect(WAITED) {
        assert!(asserted.key().counter() > key.counter());
        assert_eq!(asserted.key().key_id(), key.key_id());
        assert_eq!(asserted.key().app_id(), key.app_id());
    }

    if let Ok(models) = Models::from_json(&case.json) {
        let again = Models::from_json(models.to_json().as_bytes());
        assert_eq!(again.as_ref(), Ok(&models));
    }
    let root = decode_base64(ROOT).and_then(|der| Certificate::read(&der).ok());
    let root = root.expect("section 16.1's root");
    let url = SecretText::plain("https://mds.example/");
    let service = MetadataService::new(url, "mds.example", &[root]).expect("a service");
    // No list answers for a certificate, so no metadata is taken.
    let none = Revocation::Lists(&[]);
    let checked = answered(service.check(&Yes, &case.json, none, None, now)).expect(WAITED);
    assert!(checked.is_err());
    // With every check a caller may do without left out, what is taken is
    // kept and read again as it was.
    let loose = service
        .anchored_at(Anchor::NameAndKey)
        .overdue(Overdue::Allowed);
    let checked = loose.check(&Yes, &case.json, Revocation::Unchecked, None, now);
    if let Ok(models) = answered(checked).expect(WAITED) {
        let again = Models::from_json(models.to_json().as_bytes());
        assert!(again.is_err() || again.as_ref() == Ok(&models));
    }

    let _ = AndroidAttest::from_json(&case.json);
    let check = AndroidAttest::from_json(android_attest().as_bytes()).expect("an Android check");
    // The fuzzer's bytes as the key's certificate and the one above it, and
    // the challenge.
    let chain = [&case.data[..], &case.signature[..]];
    let attested = answered(check.attest(&Yes, &chain, &case.json, now)).expect(WAITED);
    if let Ok(attested) = attested {
        assert_eq!(attested.package(), "com.example.app");
        assert!(
            check
                .apps()
                .iter()
                .any(|app| app.package() == attested.package())
        );
        assert!(attested.security_level() >= check.security_level());
        // What is attested is described, and by the same levels.
        let read = chain.map(|der| Certificate::read(der).expect("a certificate attest read"));
        let described = KeyDescription::unverified(&read);
        if let Ok(described) = described {
            assert_eq!(described.security_level(), attested.security_level());
        }
    }
    if let Ok(certificate) = Certificate::read(&case.data) {
        let _ = KeyDescription::unverified(&[certificate]);
    }
});
