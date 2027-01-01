//! A password reset, and an address verified, by a link.

use lunarlight_testkit::KvCall;

use super::*;
use crate::contacts::{AccountContacts, Contacts};
use crate::testing::{Meddled, NOW, carrying, counted_kv, kinds};

/// A reset asked for by `address`, and the token of the link it was sent,
/// where it was sent one.
pub(super) fn forgotten(
    passwords: &Passwords,
    book: &Book,
    held: &Ports,
    address: &str,
) -> Option<String> {
    let sender = Recorded::new();
    run(passwords.forgot(&ports(book, held), &sender, address, None)).unwrap();
    let sent = sender.last()?;
    assert_eq!(sent.kind(), "reset");
    Some(sent.token().unwrap().expose().to_owned())
}

/// What setting the password a reset's `token` opens to `new` answers.
fn reset(book: &Book, held: &Ports, token: &str, new: &str) -> Result<(), SignInRefusal> {
    let sessions = Sessions::new();
    run(passwords().reset(
        &ports(book, held),
        &Recorded::new(),
        &sessions,
        token,
        &secret(new),
    ))
}

/// What setting the password a reset's `token` opens answers, over the
/// store `kv` in place of the one `held` holds.
fn reset_over<K: Kv + Current>(
    book: &Book,
    held: &Ports,
    kv: &K,
    token: &str,
) -> Result<(), SignInRefusal> {
    let ports = PasswordPorts {
        accounts: book,
        kv,
        random: &held.random,
        clock: &held.clock,
    };
    let (sessions, new) = (Sessions::new(), secret("a new password"));
    run(passwords().reset(&ports, &Recorded::new(), &sessions, token, &new))
}

/// `value` kept as a link of `kind` under the token `token`.
fn planted(held: &Ports, kind: &str, token: &str, value: &[u8]) {
    let key = vec!["auth".to_owned(), kind.to_owned(), Hash::of(token).hex()];
    run(held.kv.set_if(&key, value.to_vec(), None)).unwrap();
}

#[test]
fn a_reset_s_link_sets_one_password_and_signs_nobody_in() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let sender = Recorded::new();
    assert_eq!(
        run(passwords().forgot(&ports(&book, &held), &sender, " Ada@Example.test ", None)),
        Ok(())
    );
    let sent = sender.sent();
    let [Notice::Reset { to, token, lasts }] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    assert_eq!((to.address(), *lasts), (ADA, RESET_LASTS));
    assert_eq!(
        reset(&book, &held, token.expose(), "a new password"),
        Ok(())
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Credentials
    );
    // The link opened it once.
    assert_eq!(
        reset(&book, &held, token.expose(), "yet another one"),
        Err(SignInRefusal::NoToken)
    );
    // It verified nothing, and the reset itself began no session: the two
    // sign-ins above began the one that is kept.
    assert!(!book.account("u0").is_verified());
    assert_eq!(keys(&held, &["auth", "session"]).len(), 1);
}

/// What the store was asked for as `work` was done over `book`, by the
/// ports it is handed, over a store that held nothing.
fn store_calls(
    book: &Book,
    work: impl FnOnce(&PasswordPorts<'_, Book, Meddled<'_>, FakeRandom, StoppedClock>),
) -> Vec<(KvCall, String)> {
    let held = Ports::seeded(1);
    let counted = counted_kv(&held.kv);
    work(&PasswordPorts {
        accounts: book,
        kv: &counted,
        random: &held.random,
        clock: &held.clock,
    });
    kinds(&counted)
}

#[test]
fn a_reset_asks_the_store_the_same_whether_its_address_has_an_account_or_not() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let asked = |address: &str| {
        let sender = Recorded::new();
        let calls = store_calls(&book, |ports| {
            let answer = run(passwords().forgot(ports, &sender, address, None));
            assert_eq!(answer, Ok(()), "{address}");
        });
        (calls, sender.sent().len())
    };
    let (known, unknown) = (asked(ADA), asked("bo@example.test"));
    assert_eq!(known.0, unknown.0);
    // The token's record is the last of it, for either.
    let last = (KvCall::SetIf, "password-reset".to_owned());
    assert_eq!(unknown.0.last(), Some(&last));
    assert_eq!((known.1, unknown.1), (1, 0));
}

#[test]
fn an_account_asked_for_asks_the_store_the_same_whether_its_address_has_one_or_not() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let asked = |address: &str| {
        let sender = Recorded::new();
        let calls = store_calls(&book, |ports| {
            let answer = run(passwords().register(ports, &sender, address, &secret(GOOD), None));
            assert_eq!(answer, Ok(()), "{address}");
        });
        (calls, sender.last().unwrap().kind())
    };
    let (known, unknown) = (asked(ADA), asked("bo@example.test"));
    assert_eq!(known.0, unknown.0);
    let last = (KvCall::SetIf, "address-verify".to_owned());
    assert_eq!(known.0.last(), Some(&last));
    assert_eq!((known.1, unknown.1), ("taken", "verify"));
}

#[test]
fn a_verification_asks_the_store_nothing_for_an_account_verified_or_none() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    book.change("u0", |account| account.verified = true);
    let sender = Recorded::new();
    for subject in ["u0", "nobody"] {
        let calls = store_calls(&book, |ports| {
            let answer = run(passwords().verification(ports, &sender, subject));
            assert_eq!(answer, Ok(()), "{subject}");
        });
        assert_eq!(calls, Vec::<(KvCall, String)>::new(), "{subject}");
    }
    assert_eq!(sender.sent(), Vec::<Notice>::new());
}

#[test]
fn an_address_with_no_account_answers_the_same_where_no_token_is_drawn_or_kept() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let dry = Ports {
        random: FakeRandom::of(Vec::new()),
        ..Ports::seeded(1)
    };
    let failing = failing_kv(&held.kv, "password-reset", 0);
    let down = PasswordPorts {
        accounts: &book,
        kv: &failing,
        random: &held.random,
        clock: &held.clock,
    };
    let unavailable = SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    };
    let sender = Recorded::new();
    for address in [ADA, "bo@example.test"] {
        let undrawn = run(passwords().forgot(&ports(&book, &dry), &sender, address, None));
        assert_eq!(undrawn, Err(SignInRefusal::Unrandom), "{address}");
        let unkept = run(passwords().forgot(&down, &sender, address, None));
        assert_eq!(unkept, Err(unavailable.clone()), "{address}");
    }
    assert_eq!(sender.sent(), Vec::<Notice>::new());
}

#[test]
fn what_is_kept_for_nobody_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // One for the address with no account, and one for the address that has
    // one already, beside the one its account was sent.
    assert_eq!(
        forgotten(&passwords(), &book, &held, "bo@example.test"),
        None
    );
    let sender = Recorded::new();
    run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    let kept = |kind: &str| -> Vec<String> {
        let pairs = run(held.kv.list(&["auth".to_owned(), kind.to_owned()])).unwrap();
        let written = pairs.into_iter().map(|pair| String::from_utf8(pair.value));
        written.map(Result::unwrap).collect()
    };
    let resets = r#"{"subject":"","mark":"","address":"","expires":1800003600}"#;
    assert_eq!(kept("password-reset"), [resets]);
    let verifies = r#"{"subject":"","address":"","expires":1800086400}"#;
    assert!(kept("address-verify").contains(&verifies.to_owned()));
    // Not even an account with no name and no password.
    let nameless = Book::holding(Account::new("", "eve@example.test"));
    planted(&held, "password-reset", "guessed", resets.as_bytes());
    planted(&held, "address-verify", "guessed", verifies.as_bytes());
    let opened = reset(&nameless, &held, "guessed", "a new password");
    assert_eq!(opened, Err(SignInRefusal::NoToken));
    let proven = run(passwords().verify(&ports(&nameless, &held), "guessed", &secret(GOOD)));
    assert_eq!(proven, Err(SignInRefusal::NoToken));
}

#[test]
fn the_store_keeps_the_token_s_hash_with_whose_it_is_and_never_the_token() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let prefix = vec!["auth".to_owned(), "password-reset".to_owned()];
    let pairs = run(held.kv.list(&prefix)).unwrap();
    assert_eq!(pairs.len(), 1);
    let mut key = prefix;
    key.push(Hash::of(&token).hex());
    assert_eq!(pairs[0].key, key);
    let account = book.account("u0");
    let mark = Hash::of(account.hash.as_ref().unwrap().expose()).hex();
    let record = String::from_utf8(pairs[0].value.clone()).unwrap();
    assert_eq!(
        record,
        format!(r#"{{"subject":"u0","mark":"{mark}","address":"{ADA}","expires":1800003600}}"#)
    );
    // Nothing the store holds, under any key, is the token.
    for pair in run(held.kv.list(&[])).unwrap() {
        assert!(!pair.key.iter().any(|part| part.contains(&token)));
        assert!(!String::from_utf8_lossy(&pair.value).contains(&token));
    }
}

#[test]
fn a_reset_s_link_lasts_an_hour_unless_the_application_says() {
    assert_eq!(RESET_LASTS, Duration::from_hours(1));
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // A second short of the hour it opens the account.
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    held.later(3599);
    assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
    // At the hour it opens nothing, and is taken all the same.
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    held.later(3600);
    assert_eq!(
        reset(&book, &held, &token, "yet another one"),
        Err(SignInRefusal::TokenExpired)
    );
    assert_eq!(
        reset(&book, &held, &token, "yet another one"),
        Err(SignInRefusal::NoToken)
    );
    assert_eq!(
        keys(&held, &["auth", "password-reset"]),
        Vec::<Vec<String>>::new()
    );
    // The application names another time.
    let brief = passwords().reset_lasts(Duration::from_mins(1));
    let sender = Recorded::new();
    held.later(600);
    run(brief.forgot(&ports(&book, &held), &sender, ADA, None)).unwrap();
    let sent = sender.last().unwrap();
    let Notice::Reset { token, lasts, .. } = &sent else {
        panic!("{sent:?}");
    };
    assert_eq!(*lasts, Duration::from_mins(1));
    held.later(60);
    assert_eq!(
        reset(&book, &held, token.expose(), "yet another one"),
        Err(SignInRefusal::TokenExpired)
    );
}

#[test]
fn a_link_made_for_one_thing_opens_no_other() {
    let (book, held) = fresh();
    let verifies = registered(&book, &held, ADA, GOOD);
    let resets = forgotten(&passwords(), &book, &held, ADA).unwrap();
    assert_eq!(
        reset(&book, &held, &verifies, "a new password"),
        Err(SignInRefusal::NoToken)
    );
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &resets, &secret(GOOD))),
        Err(SignInRefusal::NoToken)
    );
    assert!(!book.account("u0").is_verified());
    // Each is still kept for what it was made for.
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &verifies, &secret(GOOD))),
        Ok("u0".to_owned())
    );
    assert_eq!(reset(&book, &held, &resets, "a new password"), Ok(()));
}

#[test]
fn a_reset_asked_for_before_the_password_changed_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // Of two links asked for, the one used ends the other.
    let first = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let second = forgotten(&passwords(), &book, &held, ADA).unwrap();
    assert_eq!(reset(&book, &held, &second, "a new password"), Ok(()));
    assert_eq!(
        reset(&book, &held, &first, "an attacker's own"),
        Err(SignInRefusal::NoToken)
    );
    // A password changed by who knows it ends the links asked for before.
    held.later(600);
    let third = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let started = signed_in(&passwords(), &book, &held, ADA, "a new password").unwrap();
    let sessions = Sessions::new();
    run(passwords().change(
        &ports(&book, &held),
        &Recorded::new(),
        &sessions,
        started.session(),
        &secret("a new password"),
        &secret("changed by hand"),
    ))
    .unwrap();
    assert_eq!(
        reset(&book, &held, &third, "an attacker's own"),
        Err(SignInRefusal::NoToken)
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "changed by hand").is_ok());
}

/// Whoever reads the mailbox an account left is not to have the account by a
/// link it was sent there.
#[test]
fn a_reset_sent_to_an_address_the_account_left_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let left = forgotten(&passwords(), &book, &held, ADA).unwrap();
    book.change("u0", |account| {
        "ada@elsewhere.test".clone_into(&mut account.address);
    });
    let refused = reset(&book, &held, &left, "an attacker's own");
    assert_eq!(refused, Err(SignInRefusal::NoToken));
    let elsewhere = "ada@elsewhere.test";
    assert!(signed_in(&passwords(), &book, &held, elsewhere, GOOD).is_ok());
    let sent = forgotten(&passwords(), &book, &held, elsewhere).unwrap();
    assert_eq!(reset(&book, &held, &sent, "a new password"), Ok(()));
}

#[test]
fn an_account_with_no_password_is_given_one_by_a_reset() {
    let book = Book::holding(Account::new("p1", "pat@example.test"));
    let held = Ports::seeded(1);
    let token = forgotten(&passwords(), &book, &held, "pat@example.test").unwrap();
    assert_eq!(reset(&book, &held, &token, "a first password"), Ok(()));
    assert!(
        signed_in(
            &passwords(),
            &book,
            &held,
            "pat@example.test",
            "a first password"
        )
        .is_ok()
    );
}

#[test]
fn a_new_password_that_is_none_leaves_the_link_as_it_was() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    assert_eq!(
        reset(&book, &held, &token, "short"),
        Err(SignInRefusal::PasswordShort)
    );
    assert_eq!(
        reset(&book, &held, &token, &"p".repeat(1025)),
        Err(SignInRefusal::PasswordLong)
    );
    assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
}

#[test]
fn a_link_is_not_spent_on_accounts_that_do_not_answer() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    book.unread.store(true, SeqCst);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::Accounts)
    );
    book.unread.store(false, SeqCst);
    book.unwritten.store(true, SeqCst);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::Accounts)
    );
    book.unwritten.store(false, SeqCst);
    // Neither set a password, and the link is kept as it was.
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    assert_eq!(keys(&held, &["auth", "password-reset"]).len(), 1);
    assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    // It set one password, and sets no other.
    assert_eq!(
        reset(&book, &held, &token, "yet another one"),
        Err(SignInRefusal::NoToken)
    );
    assert_eq!(
        keys(&held, &["auth", "password-reset"]),
        Vec::<Vec<String>>::new()
    );
}

#[test]
fn a_link_put_back_ends_when_it_would_have() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    held.later(3599);
    book.unread.store(true, SeqCst);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::Accounts)
    );
    book.unread.store(false, SeqCst);
    held.later(1);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::TokenExpired)
    );
}

#[test]
fn a_link_whose_account_is_gone_is_spent() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    book.remove("u0");
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::NoToken)
    );
    assert_eq!(
        keys(&held, &["auth", "password-reset"]),
        Vec::<Vec<String>>::new()
    );
}

#[test]
fn a_link_that_could_not_be_put_back_is_spent_and_the_outage_is_what_is_answered() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    book.unread.store(true, SeqCst);
    let losing = Losing(&held.kv);
    assert_eq!(
        reset_over(&book, &held, &losing, &token),
        Err(SignInRefusal::Accounts)
    );
    book.unread.store(false, SeqCst);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::NoToken)
    );
}

#[test]
fn a_reset_ends_every_session_of_the_account() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    registered(&book, &held, "bo@example.test", GOOD);
    let laptop = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let phone = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let other = signed_in(&passwords(), &book, &held, "bo@example.test", GOOD).unwrap();
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
    for ended in [&laptop, &phone] {
        assert_eq!(
            loaded(&held, &carrying(ended.cookie())),
            Err(SignInRefusal::NoSession)
        );
    }
    let found = loaded(&held, &carrying(other.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(other.session()));
    // Ended before the password was kept, and once it was.
    assert_eq!(
        epoch(&held, "u0"),
        Some(format!(r#"{{"epoch":2,"ended":{NOW}}}"#))
    );
    assert_eq!(epoch(&held, "u1"), None);
    // Whoever signs in with the new password is signed in.
    let after = signed_in(&passwords(), &book, &held, ADA, "a new password").unwrap();
    let found = loaded(&held, &carrying(after.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(after.session()));
}

#[test]
fn a_reset_that_set_no_password_ended_the_sessions_all_the_same() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let begun = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    book.unwritten.store(true, SeqCst);
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::Accounts)
    );
    assert_eq!(
        loaded(&held, &carrying(begun.cookie())),
        Err(SignInRefusal::NoSession)
    );
    // Ended before the password was to be kept, and after: whether it was is
    // not known.
    assert_eq!(
        epoch(&held, "u0"),
        Some(format!(r#"{{"epoch":2,"ended":{NOW}}}"#))
    );
}

/// The accounts kept the new password and their answer was lost, while
/// somebody signed in with the old one: they are out all the same.
#[test]
fn a_reset_whose_answer_was_lost_leaves_no_session_of_the_old_password() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let begun = Mutex::new(HeaderMap::new());
    let signs_in = || {
        let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
        *begun.lock().unwrap() = carrying(started.cookie());
    };
    let beside = Beside::keeping(&book, &signs_in);
    book.unanswered.store(true, SeqCst);
    let set = run(passwords().reset(
        &ports(&beside, &held),
        &Recorded::new(),
        &Sessions::new(),
        &token,
        &secret("a new password"),
    ));
    assert_eq!(set, Err(SignInRefusal::Accounts));
    book.unanswered.store(false, SeqCst);
    assert_eq!(
        loaded(&held, &begun.lock().unwrap()),
        Err(SignInRefusal::NoSession)
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
}

#[test]
fn a_reset_whose_sessions_could_not_be_ended_says_so() {
    let unavailable = Err(SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    });
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // Before the password is kept: none is set, and the link goes back.
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let before = failing_kv(&held.kv, "session-epoch", 0);
    assert_eq!(reset_over(&book, &held, &before, &token), unavailable);
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    assert_eq!(keys(&held, &["auth", "password-reset"]).len(), 1);
    // Once it is kept: the password is the new one, and the link is spent.
    let after = failing_kv(&held.kv, "session-epoch", 1);
    assert_eq!(reset_over(&book, &held, &after, &token), unavailable);
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    assert_eq!(
        keys(&held, &["auth", "password-reset"]),
        Vec::<Vec<String>>::new()
    );
}

#[test]
fn a_link_the_store_could_not_keep_is_not_sent() {
    let unavailable = Err(SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    });
    let (book, held) = fresh();
    let verifies = registered(&book, &held, ADA, GOOD);
    let sender = Recorded::new();
    for kind in ["password-reset", "address-verify"] {
        let failing = failing_kv(&held.kv, kind, 0);
        let ports = PasswordPorts {
            accounts: &book,
            kv: &failing,
            random: &held.random,
            clock: &held.clock,
        };
        let asked = match kind {
            "password-reset" => run(passwords().forgot(&ports, &sender, ADA, None)),
            _ => run(passwords().verification(&ports, &sender, "u0")),
        };
        assert_eq!(asked, unavailable, "{kind}");
    }
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    assert_eq!(
        keys(&held, &["auth", "password-reset"]),
        Vec::<Vec<String>>::new()
    );
    // The one link kept is the one the account was sent as it was made.
    assert_eq!(keys(&held, &["auth", "address-verify"]).len(), 1);
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &verifies, &secret(GOOD))),
        Ok("u0".to_owned())
    );
}

#[test]
fn a_record_that_is_no_link_s_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let mark = Hash::of(book.account("u0").hash.as_ref().unwrap().expose()).hex();
    let whole =
        format!(r#"{{"subject":"u0","mark":"{mark}","address":"{ADA}","expires":1800000001}}"#);
    let records = [
        // No UTF-8, no JSON, and an object with no second it ends at.
        b"\xff".to_vec(),
        b"[]".to_vec(),
        whole.replace(r#","expires":1800000001"#, "").into_bytes(),
        whole.replace("1800000001", r#""soon""#).into_bytes(),
        // No subject, no mark, the mark of another password, and no address.
        whole.replace(r#""subject":"u0","#, "").into_bytes(),
        whole
            .replace(&format!(r#""mark":"{mark}","#), "")
            .into_bytes(),
        whole.replace(&mark, "").into_bytes(),
        whole
            .replace(&format!(r#""address":"{ADA}","#), "")
            .into_bytes(),
    ];
    for record in records {
        planted(&held, "password-reset", "planted", &record);
        assert_eq!(
            reset(&book, &held, "planted", "a new password"),
            Err(SignInRefusal::NoToken),
            "{}",
            String::from_utf8_lossy(&record)
        );
    }
    // The same record whole, a second before it ends, opens the account.
    planted(&held, "password-reset", "planted", whole.as_bytes());
    assert_eq!(reset(&book, &held, "planted", "a new password"), Ok(()));
    assert_eq!(NOW, 1_800_000_000);
}

#[test]
fn a_store_that_does_not_answer_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        reset(&book, &held, &token, "a new password"),
        Err(SignInRefusal::Store {
            failed: FailedKind::Unavailable
        })
    );
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::Store {
            failed: FailedKind::Unavailable
        })
    );
    // The link is kept, and opens the account once the store answers.
    assert_eq!(reset(&book, &held, &token, "a new password"), Ok(()));
}

#[test]
fn a_verification_s_link_lasts_a_day_and_is_taken_once() {
    assert_eq!(VERIFY_LASTS, Duration::from_hours(24));
    let (book, held) = fresh();
    let token = registered(&book, &held, ADA, GOOD);
    let record = run(held
        .kv
        .list(&["auth".to_owned(), "address-verify".to_owned()]))
    .unwrap();
    assert_eq!(
        String::from_utf8(record[0].value.clone()).unwrap(),
        r#"{"subject":"u0","address":"ada@example.test","expires":1800086400}"#
    );
    assert_eq!(record[0].key[2], Hash::of(&token).hex());
    held.later(86_399);
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Ok("u0".to_owned())
    );
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::NoToken)
    );
    // At the day it opens nothing.
    let (book, held) = fresh();
    let token = registered(&book, &held, ADA, GOOD);
    held.later(86_400);
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::TokenExpired)
    );
    assert!(!book.account("u0").is_verified());
    // The application names another time.
    let brief = passwords().verify_lasts(Duration::from_mins(1));
    let sender = Recorded::new();
    run(brief.verification(&ports(&book, &held), &sender, "u0")).unwrap();
    let sent = sender.last().unwrap();
    let Notice::Verify { token, lasts, .. } = &sent else {
        panic!("{sent:?}");
    };
    assert_eq!(*lasts, Duration::from_mins(1));
    held.later(60);
    assert_eq!(
        run(brief.verify(&ports(&book, &held), token.expose(), &secret(GOOD))),
        Err(SignInRefusal::TokenExpired)
    );
}

#[test]
fn the_link_is_sent_again_to_an_account_that_is_not_verified_and_to_no_other() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let sender = Recorded::new();
    assert_eq!(
        run(passwords().verification(&ports(&book, &held), &sender, "u0")),
        Ok(())
    );
    let sent = sender.last().unwrap();
    assert_eq!((sent.kind(), sent.address()), ("verify", ADA));
    let token = sent.token().unwrap().expose().to_owned();
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Ok("u0".to_owned())
    );
    // Verified, it is sent nothing, and nor is an account that is none;
    // neither costs the address a mail.
    let before = keys(&held, &["auth"]);
    for subject in ["u0", "nobody"] {
        assert_eq!(
            run(passwords().verification(&ports(&book, &held), &sender, subject)),
            Ok(())
        );
    }
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    assert_eq!(keys(&held, &["auth"]), before);
}

#[test]
fn a_verification_of_an_address_the_account_left_opens_nothing() {
    let (book, held) = fresh();
    let token = registered(&book, &held, ADA, GOOD);
    book.change("u0", |account| {
        "ada@elsewhere.test".clone_into(&mut account.address);
    });
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::NoToken)
    );
    assert!(!book.account("u0").is_verified());
    // Nor does one whose account is gone, does not answer or cannot be
    // written.
    let (book, held) = fresh();
    let token = registered(&book, &held, ADA, GOOD);
    book.unread.store(true, SeqCst);
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::Accounts)
    );
    book.unread.store(false, SeqCst);
    book.unwritten.store(true, SeqCst);
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::Accounts)
    );
    book.unwritten.store(false, SeqCst);
    // No outage spent it, and an account that is gone does.
    assert_eq!(keys(&held, &["auth", "address-verify"]).len(), 1);
    book.remove("u0");
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), &token, &secret(GOOD))),
        Err(SignInRefusal::NoToken)
    );
}

/// A stranger asks for an account by Ada's address, with a password of
/// theirs, and Ada follows the link she is sent.
#[test]
fn a_stranger_s_password_is_not_on_an_account_the_address_s_holder_verified() {
    let (book, held) = fresh();
    let link = registered(&book, &held, ADA, "the stranger's own");
    let verify = |password: &str| {
        let password = secret(password);
        run(passwords().verify(&ports(&book, &held), &link, &password))
    };
    for guess in ["", GOOD, "not the stranger's"] {
        assert_eq!(verify(guess), Err(SignInRefusal::Credentials), "{guess}");
    }
    assert!(!book.account("u0").is_verified());
    let strict = passwords().verified_only();
    let stranger = signed_in(&strict, &book, &held, ADA, "the stranger's own");
    assert_eq!(stranger.unwrap_err(), SignInRefusal::Unverified);
    // She sets a password of hers, and the link she has verifies her address.
    let reset_link = forgotten(&passwords(), &book, &held, ADA).unwrap();
    assert_eq!(reset(&book, &held, &reset_link, GOOD), Ok(()));
    assert_eq!(verify(GOOD), Ok("u0".to_owned()));
    assert!(signed_in(&strict, &book, &held, ADA, GOOD).is_ok());
    assert_eq!(verify(GOOD), Err(SignInRefusal::NoToken));
}

#[test]
fn a_link_that_verifies_lets_nobody_guess_at_the_password() {
    let (book, held) = fresh();
    let link = registered(&book, &held, ADA, GOOD);
    let verify = |password: &str| {
        let password = secret(password);
        run(passwords().verify(&ports(&book, &held), &link, &password))
    };
    for _ in 0..5 {
        assert_eq!(verify("a wrong one"), Err(SignInRefusal::Credentials));
    }
    let wait = Some(Duration::from_mins(1));
    assert_eq!(verify(GOOD), Err(SignInRefusal::Throttled { wait }));
    held.later(60);
    assert_eq!(verify(GOOD), Ok("u0".to_owned()));
}

#[test]
fn a_record_that_is_no_verification_s_opens_nothing() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let records: [&[u8]; 3] = [
        br#"{"address":"ada@example.test","expires":1800000001}"#,
        br#"{"subject":"u0","expires":1800000001}"#,
        br#"{"subject":"u0","address":"ada@example.test"}"#,
    ];
    for record in records {
        planted(&held, "address-verify", "planted", record);
        assert_eq!(
            run(passwords().verify(&ports(&book, &held), "planted", &secret(GOOD))),
            Err(SignInRefusal::NoToken)
        );
    }
    assert!(!book.account("u0").is_verified());
    // A subject and an address that JSON escapes are read back as they
    // were written.
    let odd = Book::holding(Account::new("u\"0\\", "a\"da@example.test"));
    let sender = Recorded::new();
    run(passwords().verification(&ports(&odd, &held), &sender, "u\"0\\")).unwrap();
    let token = sender.last().unwrap().token().unwrap().expose().to_owned();
    assert_eq!(
        run(passwords().verify(&ports(&odd, &held), &token, &secret(GOOD))),
        Ok("u\"0\\".to_owned())
    );
}

#[test]
fn a_person_is_told_that_their_password_was_changed_or_reset() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let (sessions, told) = (Sessions::new(), Recorded::new());
    let ports = ports(&book, &held);
    let notice = Notice::PasswordChanged { to: ADA.into() };
    let token = forgotten(&passwords(), &book, &held, ADA).unwrap();
    let new = secret("a new password");
    run(passwords().reset(&ports, &told, &sessions, &token, &new)).unwrap();
    assert_eq!(told.sent(), std::slice::from_ref(&notice));
    let started = signed_in(&passwords(), &book, &held, ADA, "a new password").unwrap();
    let (session, wrong) = (started.session(), secret("a wrong one"));
    let passwords = passwords();
    let refused = run(passwords.change(&ports, &told, &sessions, session, &wrong, &new));
    assert_eq!(refused.unwrap_err(), SignInRefusal::Credentials);
    assert_eq!(told.sent().len(), 1, "nothing was changed");
    let next = secret("another password");
    run(passwords.change(&ports, &told, &sessions, session, &new, &next)).unwrap();
    assert_eq!(told.sent(), [notice.clone(), notice]);
}

#[test]
fn a_person_with_an_account_is_reached_at_the_address_it_signs_in_by() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let contacts = AccountContacts(&book);
    assert_eq!(run(contacts.contact("u0")), Ok(Some(ADA.into())));
    assert_eq!(run(contacts.contact("u1")), Ok(None));
    book.unread.store(true, SeqCst);
    assert_eq!(run(contacts.contact("u0")), Err(Unkept));
}

/// The language of the notice `asked` puts in an outbox for a request whose
/// sender reads French.
fn told_in(asked: impl FnOnce(&Outbox)) -> Option<String> {
    let sender = Recorded::new();
    asked(&sender.read_in(&"fr".parse().unwrap()));
    let sent = sender.sent();
    assert_eq!(sent.len(), 1);
    sent[0].language().map(ToString::to_string)
}

#[test]
fn a_notice_is_in_the_language_an_account_keeps_and_else_in_the_request_s() {
    let (book, held) = fresh();
    let ports = || ports(&book, &held);
    let register = |outbox: &Outbox| {
        run(passwords().register(&ports(), outbox, ADA, &secret(GOOD), None)).unwrap();
    };
    let forgot = |outbox: &Outbox| run(passwords().forgot(&ports(), outbox, ADA, None)).unwrap();
    let again = |outbox: &Outbox| run(passwords().verification(&ports(), outbox, "u0")).unwrap();
    // The account has none as it is made, nor until the application keeps one.
    assert_eq!(told_in(register).as_deref(), Some("fr"));
    assert_eq!(told_in(forgot).as_deref(), Some("fr"));
    book.change("u0", |account| {
        account.language = Some("nl".parse().unwrap());
    });
    // Whoever asks may be anybody: its holder is told in their own.
    assert_eq!(told_in(forgot).as_deref(), Some("nl"));
    // An address is let three mails at once, and one more after a while.
    held.later(600);
    assert_eq!(told_in(again).as_deref(), Some("nl"));
}

#[test]
fn whoever_has_an_address_is_told_in_their_own_language_that_somebody_asked_for_it() {
    let dutch = "nl".parse().unwrap();
    let book = Book::holding(Account::new("u0", ADA).reads(dutch));
    let held = fresh().1;
    let told = told_in(|outbox| {
        run(passwords().register(&ports(&book, &held), outbox, ADA, &secret(GOOD), None)).unwrap();
    });
    assert_eq!(told.as_deref(), Some("nl"));
}
