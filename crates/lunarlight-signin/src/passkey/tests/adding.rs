//! What a passkey asks of whoever adds it to an account that has a way in.

use std::future::ready;

use super::*;
use crate::contacts::Contact;
use crate::testing::{begun, keys};

/// The account a passkey is added to.
const ADA: &str = "account-7";

/// A registration `passkeys` begin for whoever signed in to `session`, who
/// has the passkeys `excluded`.
fn begun_adding(
    ports: &Ports,
    passkeys: &Passkeys,
    session: &Session,
    excluded: &[CredentialRecord],
) -> Result<Asked, SignInRefusal> {
    let random = drawing(REGISTRATION_CHALLENGE);
    run(passkeys.begin_adding(&ports.kv, &random, &ports.clock, session, &user(), excluded))
}

/// What adding the example's passkey to the account of `session` is
/// answered, and what its person is told.
fn added(
    ports: &Ports,
    passkeys: &Passkeys,
    browser: &HeaderMap,
    session: &Session,
) -> (Result<PasskeyRegistered, SignInRefusal>, Vec<Notice>) {
    let outbox = Recorded::new();
    let with = PasskeyPorts {
        contacts: &Whose,
        outbox: &outbox,
        kv: &ports.kv,
        verifier: &RustCrypto::verifying(),
        clock: &ports.clock,
    };
    let response = registration();
    let (sessions, response) = (Sessions::new(), response.as_bytes());
    let added = run(passkeys.finish_adding(&with, &sessions, browser, session, response));
    (added, outbox.sent())
}

/// Contacts that reach everybody at an address of their subject's.
struct Whose;

impl Contacts for Whose {
    fn contact(
        &self,
        subject: &str,
    ) -> impl Future<Output = Result<Option<Contact>, Unkept>> + Send {
        ready(Ok(Some(format!("{subject}@example.org").into())))
    }
}

#[test]
fn a_passkey_is_added_to_the_account_of_a_session_signed_in_to_just_now() {
    let ports = Ports::seeded(1);
    let (passkeys, session) = (passkeys(), begun(&ports, ADA));
    ports.later(599);
    let asked = begun_adding(&ports, &passkeys, &session, &[]).unwrap();
    let (added, sent) = added(&ports, &passkeys, &carrying(asked.cookie()), &session);
    assert!(added.is_ok());
    let to = "account-7@example.org".into();
    assert_eq!(sent, [Notice::Passkey { to }]);
}

#[test]
fn a_session_of_longer_ago_begins_no_passkey_and_finishes_none() {
    let ports = Ports::seeded(1);
    let (passkeys, session) = (passkeys(), begun(&ports, ADA));
    ports.later(599);
    let asked = begun_adding(&ports, &passkeys, &session, &[]).unwrap();
    // A ceremony of a sign-up's, which anybody begins, opens no way round.
    let sign_up = begun_registration(&ports, &passkeys, &ports.random);
    ports.later(1);
    let before = keys(&ports, &[]);
    let late = begun_adding(&ports, &passkeys, &session, &[]);
    assert_eq!(late.unwrap_err(), SignInRefusal::NotFresh);
    for ceremony in [&asked, &sign_up] {
        let browser = carrying(ceremony.cookie());
        let (late, sent) = added(&ports, &passkeys, &browser, &session);
        assert_eq!(late.unwrap_err(), SignInRefusal::NotFresh);
        assert_eq!(sent, Vec::<Notice>::new());
    }
    assert_eq!(keys(&ports, &[]), before);
    // Whoever may take longer finds the ceremony as it was.
    let longer = passkeys.fresh(Duration::from_secs(601));
    let browser = carrying(asked.cookie());
    assert!(added(&ports, &longer, &browser, &session).0.is_ok());
    assert!(begun_adding(&ports, &longer, &session, &[]).is_ok());
}

#[test]
fn a_passkey_is_added_to_no_account_but_the_one_it_was_asked_for_in() {
    let ports = Ports::seeded(1);
    let (passkeys, ada) = (passkeys(), begun(&ports, ADA));
    let none = (Some(SignInRefusal::NoFlow), Vec::<Notice>::new());
    // Bo signed in to the browser Ada asked in.
    let asked = begun_adding(&ports, &passkeys, &ada, &[]).unwrap();
    let browser = carrying(asked.cookie());
    let (bos, sent) = added(&ports, &passkeys, &browser, &begun(&ports, "account-8"));
    assert_eq!((bos.err(), sent), none);
    // A sign-up names whichever user it likes.
    let challenge = drawing(REGISTRATION_CHALLENGE);
    let sign_up = begun_registration(&ports, &passkeys, &challenge);
    let browser = carrying(sign_up.cookie());
    let (adas, sent) = added(&ports, &passkeys, &browser, &ada);
    assert_eq!((adas.err(), sent), none);
    // And what is added is asked of a session as it is finished too.
    let asked = begun_adding(&ports, &passkeys, &ada, &[]).unwrap();
    let browser = carrying(asked.cookie());
    let reached = Reached(Ok(Some("ada@example.org")));
    let (signed_up, sent) = told(&ports, &passkeys, &browser, &registration(), &reached);
    assert_eq!((signed_up.err(), sent), none);
}

#[test]
fn a_passkey_is_added_under_the_handle_the_account_s_others_have() {
    let ports = Ports::seeded(1);
    let (passkeys, ada) = (passkeys(), begun(&ports, ADA));
    let held = record(&ports, &passkeys);
    let begin = |handle: &[u8], excluded: &[CredentialRecord]| {
        let user = User::new(handle, "ada@example.org", "Ada");
        let (kv, random, clock) = (&*ports.kv, &ports.random, &ports.clock);
        run(passkeys.begin_adding(kv, random, clock, &ada, &user, excluded)).err()
    };
    let before = keys(&ports, &[]);
    let refused = Some(SignInRefusal::Setting { what: HANDLE });
    assert_eq!(begin(b"bo", std::slice::from_ref(&held)), refused);
    // One of them that is another's is as wrong.
    let theirs = held.to_json().replace(
        &encode_base64url(b"user"),
        &encode_base64url(b"someone else"),
    );
    let theirs = CredentialRecord::from_json(theirs.as_bytes()).unwrap();
    let both = [held.clone(), theirs];
    assert_eq!(begin(b"user", &both), refused);
    assert_eq!(keys(&ports, &[]), before, "no ceremony is begun");
    assert_eq!(begin(b"user", &[held]), None);
    // An account that has none yet has no handle to hold it to.
    assert_eq!(begin(b"bo", &[]), None);
}

#[test]
fn a_passkey_is_asked_for_that_is_none_the_person_has() {
    let ports = Ports::seeded(1);
    let passkeys = passkeys();
    let held = record(&ports, &passkeys);
    let id = encode_base64url(held.id());
    let first = begun_registration(&ports, &passkeys, &ports.random);
    assert!(!first.options().contains(&id));
    let more = begun_adding(&ports, &passkeys, &begun(&ports, ADA), &[held]).unwrap();
    assert!(more.options().contains(&id), "{}", more.options());
}

/// A password reset, or a sign-out, while the browser's answer is under way.
#[test]
fn a_session_ended_meanwhile_adds_no_passkey() {
    for reset in [true, false] {
        let ports = Ports::seeded(1);
        let (passkeys, ada) = (passkeys(), begun(&ports, ADA));
        let asked = begun_adding(&ports, &passkeys, &ada, &[]).unwrap();
        let sessions = Sessions::new();
        if reset {
            run(sessions.end_all(&*ports.kv, &ports.clock, ADA)).unwrap();
        } else {
            run(sessions.end(&*ports.kv, &ada)).unwrap();
        }
        let (added, sent) = added(&ports, &passkeys, &carrying(asked.cookie()), &ada);
        assert_eq!(added.unwrap_err(), SignInRefusal::NoSession, "{reset}");
        assert_eq!(sent, Vec::<Notice>::new(), "{reset}");
    }
}
