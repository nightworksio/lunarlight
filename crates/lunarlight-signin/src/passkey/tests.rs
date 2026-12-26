use lunarlight_crypto::{decode_hex, encode_base64url};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_store::Kv;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::Sessions;
use crate::account::Unkept;
use crate::testing::{Ports, Reached, Recorded, carrying, headers, overtaken, run, written};

mod adding;
mod factor;

// Web Authentication Level 3's example of section 16.2, an ES256 passkey
// with no attestation, registered for `example.org` and signed in with.

const REGISTRATION_CHALLENGE: &str =
    "00c30fb78531c464d2b6771dab8d7b603c01162f2fa486bea70f283ae556e130";
const ID: &str = "f91f391db4c9b2fde0ea70189cba3fb63f579ba6122b33ad94ff3ec330084be4";
const REGISTRATION_CLIENT_DATA: &str = "7b2274797065223a22776562617574686e2e637265617465222c226368616c6c656e6765223a22414d4d507434557878475453746e63647134313759447742466938767049612d7077386f4f755657345441222c226f726967696e223a2268747470733a2f2f6578616d706c652e6f7267222c2263726f73734f726967696e223a66616c73652c22657874726144617461223a22636c69656e74446174614a534f4e206d617920626520657874656e6465642077697468206164646974696f6e616c206669656c647320696e20746865206675747572652c207375636820617320746869733a20426b5165446a646354427258426941774a544c453551227d";
const ATTESTATION_OBJECT: &str = "a363666d74646e6f6e656761747453746d74a068617574684461746158a4bfabc37432958b063360d3ad6461c9c4735ae7f8edd46592a5e0f01452b2e4b559000000008446ccb9ab1db374750b2367ff6f3a1f0020f91f391db4c9b2fde0ea70189cba3fb63f579ba6122b33ad94ff3ec330084be4a5010203262001215820afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61225820930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220";
const AUTHENTICATION_CHALLENGE: &str =
    "39c0e7521417ba54d43e8dc95174f423dee9bf3cd804ff6d65c857c9abf4d408";
const AUTHENTICATOR_DATA: &str =
    "bfabc37432958b063360d3ad6461c9c4735ae7f8edd46592a5e0f01452b2e4b51900000000";
const AUTHENTICATION_CLIENT_DATA: &str = "7b2274797065223a22776562617574686e2e676574222c226368616c6c656e6765223a224f63446e55685158756c5455506f334a5558543049393770767a7a59425039745a63685879617630314167222c226f726967696e223a2268747470733a2f2f6578616d706c652e6f7267222c2263726f73734f726967696e223a66616c73657d";
const SIGNATURE: &str = "3046022100f50a4e2e4409249c4a853ba361282f09841df4dd4547a13a87780218deffcd380221008480ac0f0b93538174f575bf11a1dd5d78c6e486013f937295ea13653e331e87";

/// The relying party of the example, which prefers that the person is
/// verified, as the example's authenticator did not say it was.
fn passkeys() -> Passkeys {
    let party = concat!(
        r#"{"id":"example.org","name":"Example","origins":["https://example.org"],"#,
        r#""user_verification":"preferred"}"#,
    );
    Passkeys::new(RelyingParty::from_json(party.as_bytes()).unwrap())
}

/// `hex` in base64url, as the browser writes bytes in its JSON.
fn base64url(hex: &str) -> String {
    encode_base64url(&decode_hex(hex).unwrap())
}

/// Random bytes that draw `challenge` first, and the ceremony's token
/// after it.
fn drawing(challenge: &str) -> FakeRandom {
    let mut bytes = decode_hex(challenge).unwrap();
    bytes.extend([3; 32]);
    FakeRandom::of(bytes)
}

/// The browser's answer, as its `toJSON()` writes one, with `response`.
fn answered(response: Vec<(&str, New<'_>)>) -> String {
    let id = base64url(ID);
    New::Object(vec![
        ("id", New::String(&id)),
        ("rawId", New::String(&id)),
        ("type", New::String("public-key")),
        ("response", New::Object(response)),
    ])
    .compact()
}

fn registration() -> String {
    let (client_data, attestation) = (
        base64url(REGISTRATION_CLIENT_DATA),
        base64url(ATTESTATION_OBJECT),
    );
    answered(vec![
        ("clientDataJSON", New::String(&client_data)),
        ("attestationObject", New::String(&attestation)),
    ])
}

fn authentication() -> String {
    let client_data = base64url(AUTHENTICATION_CLIENT_DATA);
    let (data, signature) = (base64url(AUTHENTICATOR_DATA), base64url(SIGNATURE));
    let user = encode_base64url(b"user");
    answered(vec![
        ("clientDataJSON", New::String(&client_data)),
        ("authenticatorData", New::String(&data)),
        ("signature", New::String(&signature)),
        ("userHandle", New::String(&user)),
    ])
}

fn user() -> User<'static> {
    User::new(b"user", "ada@example.org", "Ada")
}

fn begun_registration(ports: &Ports, passkeys: &Passkeys, random: &FakeRandom) -> Asked {
    run(passkeys.begin_sign_up(&ports.kv, random, &ports.clock, &user())).unwrap()
}

fn registered(
    ports: &Ports,
    passkeys: &Passkeys,
    browser: &HeaderMap,
    response: &str,
) -> Result<PasskeyRegistered, SignInRefusal> {
    told(ports, passkeys, browser, response, &Reached(Ok(None))).0
}

/// What a registration is answered whose person `contacts` reach, and what
/// they are told.
fn told(
    ports: &Ports,
    passkeys: &Passkeys,
    browser: &HeaderMap,
    response: &str,
    contacts: &Reached,
) -> (Result<PasskeyRegistered, SignInRefusal>, Vec<Notice>) {
    let outbox = Recorded::new();
    let with = PasskeyPorts {
        contacts,
        outbox: &outbox,
        kv: &ports.kv,
        verifier: &RustCrypto::verifying(),
        clock: &ports.clock,
    };
    assert_eq!(format!("{with:?}"), "PasskeyPorts { .. }");
    let response = response.as_bytes();
    let registered = passkeys.finish_sign_up(&with, browser, "account-7", response);
    (run(registered), outbox.sent())
}

/// The example's passkey, registered.
fn record(ports: &Ports, passkeys: &Passkeys) -> CredentialRecord {
    let asked = begun_registration(ports, passkeys, &drawing(REGISTRATION_CHALLENGE));
    registered(ports, passkeys, &carrying(asked.cookie()), &registration())
        .unwrap()
        .into_record()
}

fn signed_in(
    ports: &Ports,
    passkeys: &Passkeys,
    browser: &HeaderMap,
    record: &CredentialRecord,
) -> Result<PasskeySignedIn, SignInRefusal> {
    let verifier = RustCrypto::verifying();
    let response = Passkeys::answer(authentication().as_bytes())?;
    let proving = run(Sessions::new().proving(&*ports.kv, "account-7"))?;
    run(passkeys.finish_authentication(
        &ports.kv,
        &verifier,
        &ports.clock,
        browser,
        &response,
        (proving, record),
    ))
}

#[test]
fn a_passkey_is_registered_by_the_browser_that_was_asked() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    assert!(asked.options().contains(&base64url(REGISTRATION_CHALLENGE)));
    assert_eq!(asked.cookie().name(), PASSKEY_COOKIE);
    assert_eq!(asked.cookie().max_age_seconds(), Some(600));
    let kept = run(ports.kv.list(&["auth".to_owned(), "passkey".to_owned()])).unwrap();
    assert_eq!(kept.len(), 1);
    let browser = carrying(asked.cookie());
    let registered = registered(&ports, &passkeys, &browser, &registration()).unwrap();
    assert_eq!(
        written(registered.cleared()),
        "__Host-passkey=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    assert_eq!(
        registered.registered().record().id(),
        decode_hex(ID).unwrap()
    );
    let record = registered.into_record();
    assert_eq!(record.user(), b"user");
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn a_person_is_told_of_a_passkey_registered_for_them() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    let browser = carrying(asked.cookie());
    let answer = registration();
    // One whose person cannot be looked up leaves the ceremony as it was.
    let down = Reached(Err(Unkept));
    let (refused, none) = told(&ports, &passkeys, &browser, &answer, &down);
    assert_eq!(refused.unwrap_err(), SignInRefusal::Accounts);
    assert_eq!(none, Vec::<Notice>::new());
    let ada = Reached(Ok(Some("ada@example.org")));
    let (registered, sent) = told(&ports, &passkeys, &browser, &answer, &ada);
    assert!(registered.is_ok());
    let address = "ada@example.org".to_owned();
    assert_eq!(sent, [Notice::Passkey { address }]);
    let (again, sent) = told(&ports, &passkeys, &browser, &answer, &ada);
    assert_eq!(again.unwrap_err(), SignInRefusal::NoFlow);
    assert_eq!(sent, Vec::<Notice>::new());
}

#[test]
fn whoever_signed_up_by_a_passkey_begins_no_session_that_outlives_a_reset() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    assert_eq!(record(&ports, &passkeys).user(), b"user");
    let found = overtaken(&ports, "account-7");
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn a_replayed_registration_finds_its_ceremony_taken() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    let browser = carrying(asked.cookie());
    registered(&ports, &passkeys, &browser, &registration()).unwrap();
    assert_eq!(
        registered(&ports, &passkeys, &browser, &registration()).unwrap_err(),
        SignInRefusal::NoFlow
    );
}

#[test]
fn an_answer_to_another_challenge_is_refused_and_ends_the_ceremony() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let asked = begun_registration(&ports, &passkeys, &ports.random);
    let browser = carrying(asked.cookie());
    assert_eq!(
        registered(&ports, &passkeys, &browser, &registration()).unwrap_err(),
        SignInRefusal::Passkey {
            reason: Kind::Challenge
        }
    );
    assert_eq!(
        registered(&ports, &passkeys, &browser, &registration()).unwrap_err(),
        SignInRefusal::NoFlow
    );
}

#[test]
fn an_answer_that_is_none_ends_the_ceremony_all_the_same() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    let browser = carrying(asked.cookie());
    assert_eq!(
        registered(&ports, &passkeys, &browser, "{}").unwrap_err(),
        SignInRefusal::Passkey {
            reason: Kind::Response
        }
    );
    assert_eq!(
        registered(&ports, &passkeys, &browser, &registration()).unwrap_err(),
        SignInRefusal::NoFlow
    );
}

#[test]
fn a_browser_that_names_no_ceremony_or_one_too_old_registers_nothing() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys().lasts(Duration::from_secs(60));
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    assert_eq!(asked.cookie().max_age_seconds(), Some(60));
    let elsewhere = headers(&[("cookie", "__Host-passkey=forged")]);
    assert_eq!(
        registered(&ports, &passkeys, &elsewhere, &registration()).unwrap_err(),
        SignInRefusal::NoFlow
    );
    ports.later(60);
    assert_eq!(
        registered(
            &ports,
            &passkeys,
            &carrying(asked.cookie()),
            &registration()
        )
        .unwrap_err(),
        SignInRefusal::FlowExpired
    );
}

#[test]
fn a_person_signs_in_with_their_passkey_once() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let record = record(&ports, &passkeys);
    let random = drawing(AUTHENTICATION_CHALLENGE);
    let asked = run(passkeys.begin_authentication(
        &ports.kv,
        &random,
        &ports.clock,
        std::slice::from_ref(&record),
    ))
    .unwrap();
    assert!(
        asked
            .options()
            .contains(&base64url(AUTHENTICATION_CHALLENGE))
    );
    assert!(asked.options().contains(&base64url(ID)));
    let response = Passkeys::answer(authentication().as_bytes()).unwrap();
    assert_eq!(
        response.id(),
        record.id(),
        "the record the application finds"
    );
    let browser = carrying(asked.cookie());
    let signed_in = signed_in(&ports, &passkeys, &browser, &record).unwrap();
    assert_eq!(
        written(signed_in.cleared()),
        "__Host-passkey=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax"
    );
    assert_eq!(signed_in.proven().subject(), "account-7");
    assert_eq!(signed_in.authenticated().record().user(), b"user");
    assert_eq!(signed_in.into_record().id(), record.id());
    assert_eq!(
        self::signed_in(&ports, &passkeys, &browser, &record).unwrap_err(),
        SignInRefusal::NoFlow
    );
}

#[test]
fn a_ceremony_answers_only_its_own_kind() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let record = record(&ports, &passkeys);
    let random = drawing(AUTHENTICATION_CHALLENGE);
    let signing_in =
        run(passkeys.begin_authentication(&ports.kv, &random, &ports.clock, &[])).unwrap();
    assert_eq!(
        registered(
            &ports,
            &passkeys,
            &carrying(signing_in.cookie()),
            &registration()
        )
        .unwrap_err(),
        SignInRefusal::Passkey {
            reason: Kind::Ceremony
        }
    );
    let registering = begun_registration(&ports, &passkeys, &drawing(AUTHENTICATION_CHALLENGE));
    assert_eq!(
        signed_in(&ports, &passkeys, &carrying(registering.cookie()), &record).unwrap_err(),
        SignInRefusal::Passkey {
            reason: Kind::Ceremony
        }
    );
}

#[test]
fn an_answer_that_is_no_sign_in_is_refused_as_it_is_read() {
    assert_eq!(
        Passkeys::answer(b"[]").unwrap_err(),
        SignInRefusal::Passkey {
            reason: Kind::Response
        }
    );
}

#[test]
fn no_ceremony_is_begun_for_no_user_or_without_random_bytes() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let nobody = User::new(b"", "ada@example.org", "Ada");
    assert_eq!(
        run(passkeys.begin_sign_up(&ports.kv, &ports.random, &ports.clock, &nobody)).unwrap_err(),
        SignInRefusal::Setting {
            what: "passkey ceremony's user or list"
        }
    );
    for drawn in [0, 32] {
        let random = FakeRandom::of(vec![3; drawn]);
        assert_eq!(
            run(passkeys.begin_authentication(&ports.kv, &random, &ports.clock, &[])).unwrap_err(),
            SignInRefusal::Unrandom,
            "{drawn} bytes"
        );
    }
    assert_eq!(
        run(ports.kv.list(&[])).unwrap(),
        Vec::<lunarlight_store::Pair>::new()
    );
}

#[test]
fn ceremonies_are_named_and_kept_as_the_application_says_and_shown_by_neither() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys().cookie("__Host-webauthn").unwrap().prefix("keys");
    assert_eq!(passkeys.party().id(), "example.org");
    let asked = begun_registration(&ports, &passkeys, &drawing(REGISTRATION_CHALLENGE));
    assert_eq!(asked.cookie().name(), "__Host-webauthn");
    assert_eq!(run(ports.kv.list(&["keys".to_owned()])).unwrap().len(), 1);
    assert_eq!(format!("{asked:?}"), "Asked { .. }");
    assert_eq!(
        self::passkeys().cookie("no good").unwrap_err(),
        SignInRefusal::Setting {
            what: "flow's cookie"
        }
    );
}
