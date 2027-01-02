use jiff::SignedDuration;
use lunarlight_crypto::{Algorithm, CryptoError, PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::encode_base64url;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeCrypto, FakeRandom};

use super::*;
use crate::testing::{CROSS, Example, LONG, NONE, SELF, TOP, USER, hex, now, party, run, verifier};

/// A CBOR head of the major type `major` and the number `number`, in its
/// fewest bytes.
fn head(major: u8, number: usize) -> Vec<u8> {
    let major = major << 5;
    match number {
        0..=23 => vec![major | u8::try_from(number).unwrap()],
        24..=0xff => vec![major | 0x18, u8::try_from(number).unwrap()],
        _ => [
            &[major | 0x19][..],
            &u16::try_from(number).unwrap().to_be_bytes(),
        ]
        .concat(),
    }
}

/// `text` as a CBOR text string.
fn text(text: &str) -> Vec<u8> {
    [head(3, text.len()), text.as_bytes().to_vec()].concat()
}

/// `bytes` as a CBOR byte string.
fn bytes(bytes: &[u8]) -> Vec<u8> {
    [head(2, bytes.len()), bytes.to_vec()].concat()
}

/// An attestation object of `format`, `statement` and `auth_data`.
fn object(format: &str, statement: &[u8], auth_data: &[u8]) -> Vec<u8> {
    [
        vec![0xa3],
        text("fmt"),
        text(format),
        text("attStmt"),
        statement.to_vec(),
        text("authData"),
        bytes(auth_data),
    ]
    .concat()
}

/// The authenticator data of an example's registration.
fn auth_data(example: &Example) -> Vec<u8> {
    AttestationObject::read(&hex(example.attestation_object))
        .unwrap()
        .auth_data
}

/// The statement of an example's registration.
fn statement(example: &Example) -> Vec<u8> {
    AttestationObject::read(&hex(example.attestation_object))
        .unwrap()
        .statement
}

/// `data` with its flags made `flags`.
fn flagged(mut data: Vec<u8>, flags: u8) -> Vec<u8> {
    data[32] = flags;
    data
}

/// An example's registration, its attestation object made of `format`,
/// `statement` and `auth_data`.
fn registration(
    example: &Example,
    format: &str,
    statement: &[u8],
    auth_data: &[u8],
) -> RegistrationResponse {
    RegistrationResponse::new(
        &hex(example.id),
        &hex(example.registration_client_data),
        &object(format, statement, auth_data),
    )
}

/// What `party` answers for `response` to an example's registration.
fn registered(
    party: &RelyingParty,
    example: &Example,
    response: &RegistrationResponse,
) -> Result<Registered, Error> {
    run(party.register(&verifier(), &example.registering(), response, now()))
}

/// The kind `party` refuses `response` to an example's registration with.
fn refused(
    party: &RelyingParty,
    example: &Example,
    response: &RegistrationResponse,
) -> &'static str {
    registered(party, example, response).unwrap_err().kind()
}

/// What `party` answers for `response` to an example's authentication,
/// with `record`.
fn signed_in(
    party: &RelyingParty,
    example: &Example,
    response: &AuthenticationResponse,
    record: &CredentialRecord,
) -> Result<Authenticated, Error> {
    let ceremony = example.authenticating(&[&hex(example.id)]);
    run(party.authenticate(&verifier(), &ceremony, response, record, now()))
}

/// The private key of an example, which signs as its authenticator did.
fn private(example: &Example) -> PrivateKey {
    // RFC 5915's ECPrivateKey on P-256, without its public key.
    let der = [
        &hex("30310201010420")[..],
        &hex(example.private),
        &hex("a00a06082a8648ce3d030107"),
    ]
    .concat();
    PrivateKey::from_sec1(&Secret::new(der)).unwrap()
}

/// The DER signature of `message` by an example's key.
fn signature(example: &Example, message: &[u8]) -> Vec<u8> {
    let key = private(example);
    let fixed = RustCrypto::new(FakeRandom::seeded(1))
        .signed(
            Algorithm::EcdsaP256Sha256,
            SigningKey::Private(&key),
            message,
        )
        .unwrap();
    lunarlight_crypto::Curve::P256
        .signature_to_der(&fixed)
        .unwrap()
}

/// An example's authentication with `auth_data`, signed by its key.
fn resigned(example: &Example, auth_data: &[u8]) -> AuthenticationResponse {
    let client_data = hex(example.authentication_client_data);
    AuthenticationResponse::new(
        &hex(example.id),
        &client_data,
        auth_data,
        &signature(example, &signed_over(auth_data, &client_data)),
        Some(USER),
    )
}

#[test]
fn a_passkey_without_attestation_registers_and_signs_in() {
    let party = party(r#""user_verification":"preferred""#);
    let registered = registered(&party, &NONE, &NONE.registration()).unwrap();
    assert!(!registered.user_verified());
    assert_eq!(registered.attestation(), Attestation::None);
    assert_eq!(registered.extensions(), None);
    let record = registered.record();
    assert_eq!(record.id(), hex(NONE.id));
    assert_eq!(record.user(), USER);
    assert_eq!(record.algorithm(), -7);
    assert_eq!(record.sign_count(), 0);
    assert_eq!(
        record.aaguid(),
        &<[u8; 16]>::try_from(hex("8446ccb9ab1db374750b2367ff6f3a1f")).unwrap()
    );
    assert_eq!(record.format(), Format::None);
    assert_eq!(record.attestation(), Attestation::None);
    assert!(!record.uv_initialized());
    assert!(record.backup_eligible() && record.backup_state());
    assert_eq!(record.transports(), [] as [String; 0]);
    assert_eq!(record.discoverable(), None);
    let record = registered.clone().into_record();
    let signed_in = signed_in(&party, &NONE, &NONE.authentication(), &record).unwrap();
    assert!(!signed_in.user_verified());
    assert!(!signed_in.counter_regressed());
    assert_eq!(signed_in.extensions(), None);
    assert_eq!(signed_in.record(), &record);
    assert_eq!(signed_in.into_record(), record);
}

#[test]
fn a_self_attested_passkey_registers_verified_and_signs_in_where_verifying_is_preferred() {
    let registered = registered(&party(""), &SELF, &SELF.registration()).unwrap();
    assert!(registered.user_verified());
    assert_eq!(registered.attestation(), Attestation::SelfSigned);
    let record = registered.into_record();
    assert!(record.uv_initialized());
    assert_eq!(record.format(), Format::Packed);
    assert_eq!(record.attestation(), Attestation::SelfSigned);
    let refused = signed_in(&party(""), &SELF, &SELF.authentication(), &record).unwrap_err();
    assert_eq!(refused.reason(), Kind::UserVerified);
    let preferred = party(r#""user_verification":"discouraged""#);
    let signed_in = signed_in(&preferred, &SELF, &SELF.authentication(), &record).unwrap();
    // The assertion says the passkey is no longer backed up, and the user
    // is not verified this time: one who ever was stays so.
    assert!(!signed_in.record().backup_state());
    assert!(signed_in.record().uv_initialized());
    assert!(!signed_in.user_verified());
}

#[test]
fn a_ceremony_in_a_frame_is_taken_where_its_page_is_named() {
    let named = party(r#""top_origins":["https://example.com"],"user_verification":"preferred""#);
    let framed = party(
        r#""top_origins":["https://example.com"],"unnamed_top":"allowed","user_verification":"preferred""#,
    );
    for example in [&CROSS, &TOP] {
        assert_eq!(
            refused(
                &party(r#""user_verification":"preferred""#),
                example,
                &example.registration()
            ),
            "cross_origin"
        );
        let record = example.record(&framed);
        signed_in(&framed, example, &example.authentication(), &record).unwrap();
    }
    TOP.record(&named);
    let elsewhere = party(
        r#""top_origins":["https://example.net"],"unnamed_top":"allowed","user_verification":"preferred""#,
    );
    assert_eq!(refused(&elsewhere, &TOP, &TOP.registration()), "top_origin");
    // A browser that names no page is taken only where the relying party
    // takes one that does not.
    CROSS.record(&elsewhere);
    assert_eq!(refused(&named, &CROSS, &CROSS.registration()), "top_origin");
}

#[test]
fn a_passkey_of_the_longest_id_registers_and_signs_in() {
    let party = party(r#""user_verification":"preferred""#);
    let record = LONG.record(&party);
    assert_eq!(record.id().len(), MOST_ID_BYTES);
    signed_in(&party, &LONG, &LONG.authentication(), &record).unwrap();
}

#[test]
fn a_registration_is_refused_where_its_ceremony_is_not_one_or_has_lapsed() {
    let party = party("");
    let other = SELF.authenticating(&[]);
    let refused = run(party.register(&verifier(), &other, &SELF.registration(), now()));
    assert_eq!(refused.unwrap_err().reason(), Kind::Ceremony);
    let last = now().checked_add(SignedDuration::from_secs(300)).unwrap();
    run(party.register(&verifier(), &SELF.registering(), &SELF.registration(), last)).unwrap();
    let late = last.checked_add(SignedDuration::from_secs(1)).unwrap();
    let refused = run(party.register(&verifier(), &SELF.registering(), &SELF.registration(), late));
    assert_eq!(refused.unwrap_err().reason(), Kind::Expired);
}

#[test]
fn a_registration_is_refused_for_its_client_data() {
    let party = party("");
    let challenge = encode_base64url(&hex(SELF.registration_challenge));
    let cases = [
        (
            format!(
                r#"{{"type":"webauthn.get","challenge":"{challenge}","origin":"https://example.org"}}"#
            ),
            "type",
        ),
        (
            r#"{"type":"webauthn.create","challenge":"AAAA","origin":"https://example.org"}"#
                .to_owned(),
            "challenge",
        ),
        (
            format!(
                r#"{{"type":"webauthn.create","challenge":"{challenge}","origin":"https://example.com"}}"#
            ),
            "origin",
        ),
        (
            format!(r#"{{"type":"webauthn.create","challenge":"{challenge}"}}"#),
            "client_data",
        ),
        ("[]".to_owned(), "client_data"),
    ];
    for (client_data, kind) in cases {
        let response = RegistrationResponse::new(
            &hex(SELF.id),
            client_data.as_bytes(),
            &hex(SELF.attestation_object),
        );
        assert_eq!(refused(&party, &SELF, &response), kind, "{client_data}");
    }
}

#[test]
fn a_registration_is_refused_for_its_attestation_object() {
    let party = party("");
    let data = auth_data(&SELF);
    let cases = [
        (vec![0xa0], "attestation_object"),
        (
            [&object("none", &[0xa0], &data)[..], &[0]].concat(),
            "attestation_object",
        ),
        (
            [
                &[0xa2][..],
                &text("fmt"),
                &text("none"),
                &text("attStmt"),
                &[0xa0],
            ]
            .concat(),
            "attestation_object",
        ),
        (
            [
                &[0xa3][..],
                &text("fmt"),
                &[1],
                &text("attStmt"),
                &[0xa0],
                &text("authData"),
                &bytes(&data),
            ]
            .concat(),
            "attestation_object",
        ),
        (
            [
                &[0xa3][..],
                &text("fmt"),
                &text("none"),
                &text("attStmt"),
                &[0x80],
                &text("authData"),
                &bytes(&data),
            ]
            .concat(),
            "attestation_object",
        ),
        (
            [
                &[0xa3][..],
                &text("fmt"),
                &text("none"),
                &text("attStmt"),
                &[0xa0],
                &text("authData"),
                &text("x"),
            ]
            .concat(),
            "attestation_object",
        ),
        (
            [
                &[0xa4][..],
                &text("fmt"),
                &text("none"),
                &text("attStmt"),
                &[0xa0],
                &text("authData"),
                &bytes(&data),
                &text("more"),
                &[0],
            ]
            .concat(),
            "attestation_object",
        ),
    ];
    for (object, kind) in cases {
        let response =
            RegistrationResponse::new(&hex(SELF.id), &hex(SELF.registration_client_data), &object);
        assert_eq!(refused(&party, &SELF, &response), kind);
    }
}

#[test]
fn a_registration_is_refused_for_its_authenticator_data() {
    let preferred = party(r#""user_verification":"preferred""#);
    let data = auth_data(&SELF);
    let attested = |flags| registration(&SELF, "none", &[0xa0], &flagged(data.clone(), flags));
    assert_eq!(
        refused(&preferred, &SELF, &attested(0x05)),
        "authenticator_data"
    );
    assert_eq!(refused(&preferred, &SELF, &attested(0x44)), "user_present");
    assert_eq!(refused(&party(""), &SELF, &attested(0x41)), "user_verified");
    assert_eq!(refused(&preferred, &SELF, &attested(0x51)), "backup_state");
    let device_bound = party(r#""backup":"refused""#);
    assert_eq!(
        refused(&device_bound, &SELF, &attested(0x4d)),
        "backup_eligible"
    );
    registered(&device_bound, &SELF, &attested(0x45)).unwrap();
    let elsewhere = RelyingParty::builder("example.com", "Example")
        .origin("https://example.org")
        .build()
        .unwrap();
    assert_eq!(
        refused(&elsewhere, &SELF, &SELF.registration()),
        "rp_id_hash"
    );
    let truncated = registration(&SELF, "none", &[0xa0], &data[..40]);
    assert_eq!(refused(&preferred, &SELF, &truncated), "authenticator_data");
}

#[test]
fn a_registration_is_refused_for_its_passkey_id() {
    let default = party("");
    let other = RegistrationResponse::new(
        &[1; 32],
        &hex(SELF.registration_client_data),
        &hex(SELF.attestation_object),
    );
    assert_eq!(refused(&default, &SELF, &other), "id");
    // The data of the longest id with one byte more.
    let data = auth_data(&LONG);
    let longer = [
        &data[..53],
        &[0x04, 0x00],
        &data[55..1078],
        &[7],
        &data[1078..],
    ]
    .concat();
    let response = RegistrationResponse::new(
        &longer[55..1079],
        &hex(LONG.registration_client_data),
        &object("none", &[0xa0], &longer),
    );
    assert_eq!(
        refused(
            &party(r#""user_verification":"preferred""#),
            &LONG,
            &response
        ),
        "id"
    );
}

#[test]
fn a_registration_is_refused_for_its_key() {
    let data = auth_data(&SELF);
    let key_at = 55 + 32;
    let rekeyed =
        |key: &[u8]| registration(&SELF, "none", &[0xa0], &[&data[..key_at], key].concat());
    // ES256 is not among Ed25519 alone.
    assert_eq!(
        refused(&party(r#""algorithms":[-8]"#), &SELF, &SELF.registration()),
        "algorithm"
    );
    // ES512, which is not read here, is refused as an algorithm not taken.
    assert_eq!(
        refused(&party(""), &SELF, &rekeyed(&hex("a301020338232003"))),
        "algorithm"
    );
    // A key that names no algorithm, or an EC2 key with no point.
    assert_eq!(
        refused(&party(""), &SELF, &rekeyed(&hex("a10102"))),
        "public_key"
    );
    assert_eq!(
        refused(&party(""), &SELF, &rekeyed(&hex("a201020326"))),
        "public_key"
    );
    // An RSA key of 1024 bits is read, and too short to trust.
    let short = [
        &hex("a4010303390100205880")[..],
        &[0xc5; 128],
        &hex("2143010001"),
    ]
    .concat();
    assert_eq!(refused(&party(""), &SELF, &rekeyed(&short)), "public_key");
}

#[test]
fn a_registration_is_refused_for_its_format() {
    let data = auth_data(&SELF);
    // A format's name is matched as it is written.
    assert_eq!(
        refused(
            &party(""),
            &SELF,
            &registration(&SELF, "TPM", &[0xa0], &data)
        ),
        "unsupported_format"
    );
    assert_eq!(
        refused(
            &party(""),
            &SELF,
            &registration(&SELF, "tpm", &[0xa0], &data)
        ),
        "format_not_allowed"
    );
    assert_eq!(
        refused(
            &party(""),
            &SELF,
            &registration(&SELF, "android-safetynet", &[0xa0], &data)
        ),
        "unsupported_format"
    );
    let packed_only = party(r#""formats":["packed"]"#);
    assert_eq!(
        refused(
            &packed_only,
            &SELF,
            &registration(&SELF, "none", &[0xa0], &data)
        ),
        "format_not_allowed"
    );
}

#[test]
fn a_registration_is_refused_for_its_statement() {
    let party = party("");
    let data = auth_data(&SELF);
    let signed = statement(&SELF);
    let packed = |statement: &[u8]| registration(&SELF, "packed", statement, &data);
    assert_eq!(
        refused(
            &party,
            &SELF,
            &registration(&SELF, "none", &[0xa1, 0x60, 0x60], &data)
        ),
        "attestation_statement"
    );
    // Without a signature, with ECDAA's key, and with no algorithm.
    assert_eq!(
        refused(
            &party,
            &SELF,
            &packed(&[&[0xa1][..], &text("alg"), &[0x26]].concat())
        ),
        "attestation_statement"
    );
    assert_eq!(
        refused(
            &party,
            &SELF,
            &packed(&[&[0xa3][..], &signed[1..], &text("ecdaaKeyId"), &bytes(&[1])].concat())
        ),
        "attestation_statement"
    );
    assert_eq!(
        refused(
            &party,
            &SELF,
            &packed(&[&[0xa1][..], &text("sig"), &bytes(&[1])].concat())
        ),
        "attestation_statement"
    );
    // Signed under EdDSA by a key of ES256.
    let eddsa = [&[0xa2][..], &text("alg"), &[0x27], &signed[6..]].concat();
    assert_eq!(
        refused(&party, &SELF, &packed(&eddsa)),
        "attestation_algorithm"
    );
    // With a certificate that is not one.
    let chained = [
        &[0xa3][..],
        &signed[1..],
        &text("x5c"),
        &[0x81],
        &bytes(&[0x30]),
    ]
    .concat();
    assert_eq!(refused(&party, &SELF, &packed(&chained)), "certificate");
    // A signature of another message, and one that is not DER.
    let mut wrong = signed.clone();
    let last = wrong.len() - 1;
    wrong[last] ^= 1;
    assert_eq!(
        refused(&party, &SELF, &packed(&wrong)),
        "attestation_signature"
    );
    let undone = [
        &[0xa2][..],
        &signed[1..6],
        &text("sig"),
        &bytes(&[0x30, 0x00]),
    ]
    .concat();
    assert_eq!(
        refused(&party, &SELF, &packed(&undone)),
        "attestation_signature"
    );
}

#[test]
fn a_verifier_that_will_not_check_refuses_the_ceremony_as_unverifiable() {
    let party = party(r#""user_verification":"preferred""#);
    let fake = FakeCrypto::new();
    let unsupported = CryptoError::Unsupported {
        algorithm: Algorithm::EcdsaP256Sha256,
    };
    fake.fail_next(unsupported.clone());
    let refused =
        run(party.register(&fake, &SELF.registering(), &SELF.registration(), now())).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unverifiable);
    assert_eq!(refused.crypto(), Some(&unsupported));
    let record = NONE.record(&party);
    fake.fail_next(unsupported);
    let ceremony = NONE.authenticating(&[]);
    let refused = run(party.authenticate(&fake, &ceremony, &NONE.authentication(), &record, now()))
        .unwrap_err();
    assert_eq!(refused.reason(), Kind::Unverifiable);
}

#[test]
fn an_authentication_is_refused_where_its_ceremony_is_not_one_or_has_lapsed() {
    let party = party(r#""user_verification":"preferred""#);
    let record = NONE.record(&party);
    let answer = |ceremony: &Ceremony, at| {
        run(party.authenticate(&verifier(), ceremony, &NONE.authentication(), &record, at))
    };
    assert_eq!(
        answer(&NONE.registering(), now()).unwrap_err().reason(),
        Kind::Ceremony
    );
    let late = now().checked_add(SignedDuration::from_secs(301)).unwrap();
    assert_eq!(
        answer(&NONE.authenticating(&[]), late)
            .unwrap_err()
            .reason(),
        Kind::Expired
    );
}

#[test]
fn an_authentication_is_refused_for_a_passkey_or_a_user_it_did_not_allow() {
    let party = party(r#""user_verification":"preferred""#);
    let record = NONE.record(&party);
    let answer =
        |ceremony: &Ceremony, response: &AuthenticationResponse, record: &CredentialRecord| {
            run(party.authenticate(&verifier(), ceremony, response, record, now()))
                .map_err(|error| error.kind())
        };
    let named = NONE.authenticating(&[&hex(NONE.id)]);
    let anyone = NONE.authenticating(&[]);
    let others = NONE.authenticating(&[&[1; 16]]);
    let response = NONE.authentication();
    assert_eq!(
        answer(&others, &response, &record).unwrap_err(),
        "not_allowed"
    );
    let elsewhere = LONG.record(&party);
    assert_eq!(
        answer(&named, &response, &elsewhere).unwrap_err(),
        "not_allowed"
    );
    let handless = AuthenticationResponse::new(
        &hex(NONE.id),
        &hex(NONE.authentication_client_data),
        &hex(NONE.authenticator_data),
        &hex(NONE.signature),
        Some(&[]),
    );
    assert_eq!(handless.user_handle(), None);
    assert_eq!(
        answer(&anyone, &handless, &record).unwrap_err(),
        "user_handle"
    );
    answer(&named, &handless, &record).unwrap();
    let stranger = AuthenticationResponse::new(
        &hex(NONE.id),
        &hex(NONE.authentication_client_data),
        &hex(NONE.authenticator_data),
        &hex(NONE.signature),
        Some(b"stranger"),
    );
    assert_eq!(
        answer(&named, &stranger, &record).unwrap_err(),
        "user_handle"
    );
    answer(&anyone, &response, &record).unwrap();
}

#[test]
fn an_authentication_is_refused_for_its_data_and_its_signature() {
    let party = party(r#""user_verification":"preferred""#);
    let record = NONE.record(&party);
    let data = hex(NONE.authenticator_data);
    let refused = |response: &AuthenticationResponse, record: &CredentialRecord| {
        signed_in(&party, &NONE, response, record)
            .unwrap_err()
            .kind()
    };
    let wrong_type = AuthenticationResponse::new(
        &hex(NONE.id),
        &hex(NONE.registration_client_data),
        &data,
        &hex(NONE.signature),
        Some(USER),
    );
    assert_eq!(refused(&wrong_type, &record), "type");
    assert_eq!(
        refused(&resigned(&NONE, &[&data[..], &[0]].concat()), &record),
        "authenticator_data"
    );
    assert_eq!(
        refused(&resigned(&NONE, &flagged(auth_data(&NONE), 0x59)), &record),
        "authenticator_data"
    );
    assert_eq!(
        refused(&resigned(&NONE, &flagged(data.clone(), 0x18)), &record),
        "user_present"
    );
    assert_eq!(
        refused(&resigned(&NONE, &flagged(data.clone(), 0x11)), &record),
        "backup_state"
    );
    assert_eq!(
        refused(&resigned(&NONE, &flagged(data.clone(), 0x01)), &record),
        "backup_eligible"
    );
    let mut wrong = hex(NONE.signature);
    wrong[10] ^= 1;
    let forged = AuthenticationResponse::new(
        &hex(NONE.id),
        &hex(NONE.authentication_client_data),
        &data,
        &wrong,
        Some(USER),
    );
    assert_eq!(refused(&forged, &record), "signature");
    let garbled = AuthenticationResponse::new(
        &hex(NONE.id),
        &hex(NONE.authentication_client_data),
        &data,
        &[0x30, 0],
        Some(USER),
    );
    assert_eq!(refused(&garbled, &record), "signature");
    let mut unreadable = record.clone();
    unreadable.key = vec![0xa0];
    assert_eq!(refused(&NONE.authentication(), &unreadable), "public_key");
}

#[test]
fn a_counter_that_did_not_go_up_is_refused_or_told_of() {
    let party = party(r#""user_verification":"preferred""#);
    let mut record = NONE.record(&party);
    record.sign_count = 5;
    let at = |count: u32| {
        let mut data = hex(NONE.authenticator_data);
        data[33..37].copy_from_slice(&count.to_be_bytes());
        resigned(&NONE, &data)
    };
    for count in [0, 5] {
        let refused = signed_in(&party, &NONE, &at(count), &record).unwrap_err();
        assert_eq!(refused.reason(), Kind::Counter);
    }
    let counted = signed_in(&party, &NONE, &at(6), &record).unwrap();
    assert!(!counted.counter_regressed());
    assert_eq!(counted.record().sign_count(), 6);
    let unchecked =
        crate::testing::party(r#""user_verification":"preferred","counter":"unchecked""#);
    let told = signed_in(&unchecked, &NONE, &at(2), &record).unwrap();
    assert!(told.counter_regressed());
    assert_eq!(told.record().sign_count(), 5);
    // An authenticator that counts nothing writes 0, which is no sign.
    record.sign_count = 0;
    assert!(
        !signed_in(&party, &NONE, &at(0), &record)
            .unwrap()
            .counter_regressed()
    );
}

#[test]
fn extensions_the_authenticator_answered_with_are_handed_over() {
    let party = party(r#""user_verification":"preferred""#);
    let record = NONE.record(&party);
    // credProtect, as a security key answers it unasked.
    let extensions = [&[0xa1][..], &text("credProtect"), &[0x02]].concat();
    let data = [
        &flagged(hex(NONE.authenticator_data), 0x99)[..],
        &extensions,
    ]
    .concat();
    let signed_in = signed_in(&party, &NONE, &resigned(&NONE, &data), &record).unwrap();
    assert_eq!(signed_in.extensions(), Some(&extensions[..]));
    let registered = registered(
        &party,
        &NONE,
        &registration(
            &NONE,
            "none",
            &[0xa0],
            &[&flagged(auth_data(&NONE), 0xd9)[..], &extensions].concat(),
        ),
    )
    .unwrap();
    assert_eq!(registered.extensions(), Some(&extensions[..]));
}
