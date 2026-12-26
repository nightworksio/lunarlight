//! What a sign-in by passkey is to an account that has a second factor.

use lunarlight_crypto::{Algorithm, PrivateKey, SharedKey, Signer, SigningKey};
use lunarlight_secret::Secret;
use lunarlight_token::{Hash, Totp};

use super::*;
use crate::testing::loaded;
use crate::{FactorPorts, SecondFactor, SignInStep};

/// The first key of RFC 8032 (section 7.1), as an authenticator's: its
/// seed, and its public half.
const SEED: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
const PUBLIC: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

/// The COSE key of an Ed25519 key, up to its 32 bytes.
const COSE: &str = "a4010103272006215820";

/// The example's authenticator data, whose flags say that the person was
/// verified as well.
const VERIFIED_DATA: &str =
    "bfabc37432958b063360d3ad6461c9c4735ae7f8edd46592a5e0f01452b2e4b51d00000000";

/// The account the passkey is kept with.
const ADA: &str = "account-7";

/// The example's passkey, its key one the test signs with.
fn signing_record(ports: &Ports, passkeys: &Passkeys) -> CredentialRecord {
    let record = record(ports, passkeys);
    let key = encode_base64url(record.key());
    let json = record
        .to_json()
        .replace(&key, &base64url(&format!("{COSE}{PUBLIC}")))
        .replace(r#""algorithm":-7"#, r#""algorithm":-8"#);
    CredentialRecord::from_json(json.as_bytes()).unwrap()
}

/// The answer of an authenticator that verified the person.
fn verified() -> String {
    let client_data = decode_hex(AUTHENTICATION_CLIENT_DATA).unwrap();
    let client_data = String::from_utf8(client_data).unwrap();
    let message = format!("{VERIFIED_DATA}{}", Hash::of(&client_data).hex());
    let seed = Secret::new(decode_hex(SEED).unwrap());
    let key = PrivateKey::from_ed25519(&seed).unwrap();
    let authenticator = RustCrypto::new(FakeRandom::seeded(1));
    let signature = run(authenticator.sign(
        Algorithm::Ed25519,
        SigningKey::Private(&key),
        &decode_hex(&message).unwrap(),
    ))
    .unwrap();
    let (client_data, data) = (
        encode_base64url(client_data.as_bytes()),
        base64url(VERIFIED_DATA),
    );
    let (signature, user) = (encode_base64url(&signature), encode_base64url(b"user"));
    answered(vec![
        ("clientDataJSON", New::String(&client_data)),
        ("authenticatorData", New::String(&data)),
        ("signature", New::String(&signature)),
        ("userHandle", New::String(&user)),
    ])
}

/// The sign-in to [`ADA`] that `response` is, by the passkey `record`.
fn by_passkey(ports: &Ports, record: &CredentialRecord, response: &str) -> PasskeySignedIn {
    let passkeys = passkeys();
    let random = drawing(AUTHENTICATION_CHALLENGE);
    let asked = run(passkeys.begin_authentication(&ports.kv, &random, &ports.clock, &[])).unwrap();
    let proving = run(Sessions::new().proving(&*ports.kv, ADA)).unwrap();
    run(passkeys.finish_authentication(
        &ports.kv,
        &RustCrypto::verifying(),
        &ports.clock,
        &carrying(asked.cookie()),
        &Passkeys::answer(response.as_bytes()).unwrap(),
        (proving, record),
    ))
    .unwrap()
}

#[test]
fn a_passkey_that_verified_the_person_asks_for_no_code_and_another_does() {
    let ports = Ports::seeded(1);
    let example = record(&ports, &passkeys());
    let signing = signing_record(&ports, &passkeys());
    let plain = by_passkey(&ports, &example, &authentication());
    let whole = by_passkey(&ports, &signing, &verified());
    assert!(!plain.authenticated().user_verified());
    assert!(whole.authenticated().user_verified());

    let key = SharedKey::new(Secret::new(vec![7; 32])).unwrap();
    let factor = SecondFactor::new("Notes", key, Sessions::new()).unwrap();
    let sealer = RustCrypto::new(FakeRandom::seeded(2));
    let told = Recorded::new();
    let with = FactorPorts {
        contacts: &Reached(Ok(None)),
        outbox: &told,
        kv: &*ports.kv,
        sealer: &sealer,
        random: &ports.random,
        clock: &ports.clock,
    };
    let none = HeaderMap::new();
    let begun = |signed_in: &PasskeySignedIn| {
        let begun = factor.begin_with_passkey(&with, &none, signed_in);
        run(begun).unwrap()
    };
    // With no second factor either signs in.
    let SignInStep::SignedIn(started) = begun(&plain) else {
        panic!("the account has no second factor");
    };
    let session = started.session();
    let shown = run(factor.enrol(&with, session, "ada")).unwrap();
    let totp = Totp::from_base32(shown.secret().expose()).unwrap();
    let step = Totp::step_of(ports.clock.now()).unwrap();
    let code = Secret::new(totp.code(step).unwrap().expose().to_owned());
    run(factor.confirm(&with, session, &code)).unwrap();
    assert!(matches!(begun(&plain), SignInStep::Half(_)));
    let SignInStep::SignedIn(started) = begun(&whole) else {
        panic!("the passkey was two factors");
    };
    assert_eq!(started.session().subject(), ADA);

    // Each was judged before the account's sessions were all ended, and what
    // it begins after is ended with them.
    run(Sessions::new().end_all(&*ports.kv, &ports.clock, ADA)).unwrap();
    let SignInStep::SignedIn(started) = begun(&whole) else {
        panic!("the passkey was two factors");
    };
    let found = loaded(&ports, &carrying(started.cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
    let SignInStep::Half(half) = begun(&plain) else {
        panic!("the account has a second factor");
    };
    let browser = carrying(half.cookie());
    let waiting = factor.waiting(&*ports.kv, &ports.clock, &browser);
    assert_eq!(run(waiting), Err(SignInRefusal::NoFlow));
}
