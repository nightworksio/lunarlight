//! Signing in, and a password changed.

use super::*;
use crate::testing::{Between, NOW, carrying};

/// What changing the password of the account `started` is of answers.
fn changed(
    passwords: &Passwords,
    book: &Book,
    held: &Ports,
    started: &Started,
    (current, new): (&str, &str),
) -> Result<Started, SignInRefusal> {
    let sessions = Sessions::new();
    let ports = ports(book, held);
    let (current, new) = (secret(current), secret(new));
    run(passwords.change(
        &ports,
        &Recorded::new(),
        &sessions,
        started.session(),
        &current,
        &new,
    ))
}

#[test]
fn the_address_and_its_password_begin_a_session_for_the_account() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // An address is one, however it is written.
    let started = signed_in(&passwords(), &book, &held, " ADA@Example.test", GOOD).unwrap();
    assert_eq!(started.session().subject(), "u0");
    let found = loaded(&held, &carrying(started.cookie())).unwrap().unwrap();
    assert_eq!(found.subject(), "u0");
    // An account whose address is not verified signs in, unless the
    // application says otherwise.
    assert!(!book.account("u0").is_verified());
}

#[test]
fn signing_in_ends_the_session_the_browser_carried() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let first = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let browser = carrying(first.cookie());
    let sessions = Sessions::new();
    let ports = ports(&book, &held);
    let second =
        run(passwords().sign_in(&ports, &sessions, &browser, ADA, &secret(GOOD), None)).unwrap();
    assert_ne!(
        first.cookie().value().expose(),
        second.cookie().value().expose()
    );
    assert_eq!(loaded(&held, &browser), Err(SignInRefusal::NoSession));
    assert!(loaded(&held, &carrying(second.cookie())).unwrap().is_some());
}

#[test]
fn a_password_proven_alone_begins_and_ends_no_session() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let prove = |password: &str| {
        let ports = ports(&book, &held);
        run(passwords().prove(&ports, &Sessions::new(), ADA, &secret(password), None))
    };
    assert_eq!(prove(GOOD).unwrap().subject(), "u0");
    assert_eq!(prove("no").unwrap_err(), SignInRefusal::Credentials);
    assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
}

#[test]
fn an_old_password_begins_no_session_that_outlives_the_reset_it_was_judged_beside() {
    let signing_in = |after: usize| {
        let (book, held) = fresh();
        registered(&book, &held, ADA, GOOD);
        // As a reset does: the sessions ended before the password is kept,
        // and once it is.
        let reset = || {
            let ended = || run(Sessions::new().end_all(&*held.kv, &held.clock, "u0")).unwrap();
            ended();
            book.change("u0", |account| account.hash = Some(hashed(CHEAP, RESET)));
            ended();
        };
        let beside = Beside::reading(&book, after, &reset);
        let with = ports(&beside, &held);
        let (sessions, none) = (Sessions::new(), HeaderMap::new());
        let begun = run(passwords().sign_in(&with, &sessions, &none, ADA, &secret(GOOD), None));
        begun.map(|begun| loaded(&held, &carrying(begun.cookie())))
    };
    // Reset before the password that is judged is read, it is another.
    assert_eq!(signing_in(1).unwrap_err(), SignInRefusal::Credentials);
    // Reset after it, the session is ended with those before it.
    assert_eq!(signing_in(2).unwrap(), Err(SignInRefusal::NoSession));
    // With no reset beside it, it stands.
    assert!(matches!(signing_in(3), Ok(Ok(Some(_)))));
}

#[test]
fn an_address_that_names_another_account_as_it_is_read_again_signs_nobody_in() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let moved = || book.change("u0", |account| account.subject = "u9".to_owned());
    let beside = Beside::reading(&book, 1, &moved);
    let with = ports(&beside, &held);
    let proven = run(passwords().prove(&with, &Sessions::new(), ADA, &secret(GOOD), None));
    assert_eq!(proven.unwrap_err(), SignInRefusal::Credentials);
}

#[test]
fn whatever_signs_nobody_in_is_refused_alike() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // An account that signs in by a passkey alone has no password.
    book.accounts
        .lock()
        .unwrap()
        .push(Account::new("p1", "pat@example.test"));
    let refused = [
        (ADA, "another password"),
        (ADA, ""),
        ("nobody@example.test", GOOD),
        ("pat@example.test", GOOD),
        ("pat@example.test", ""),
        ("", GOOD),
    ];
    for (address, password) in refused {
        let answered = signed_in(&passwords(), &book, &held, address, password);
        assert_eq!(
            answered.unwrap_err(),
            SignInRefusal::Credentials,
            "{address}"
        );
    }
    // None of them began a session.
    assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
}

#[test]
fn an_address_with_no_account_costs_the_hashing_of_a_password_all_the_same() {
    let book = Book::holding(Account::new("u0", ADA).password(hashed(CHEAP, GOOD)));
    book.accounts
        .lock()
        .unwrap()
        .push(Account::new("p1", "pat@example.test"));
    // Each has the sixteen bytes of one salt to give.
    let salted = || Ports {
        random: FakeRandom::of(vec![1; 16]),
        ..Ports::seeded(1)
    };
    // No account, and an account with no password: a hash is made.
    for address in ["nobody@example.test", "pat@example.test"] {
        let held = salted();
        let answered = signed_in(&passwords(), &book, &held, address, GOOD);
        assert_eq!(answered.unwrap_err(), SignInRefusal::Credentials);
        assert!(drained(&held.random), "{address}");
    }
    // A wrong password is checked against the hash that is kept, which
    // costs as much and draws nothing.
    let held = salted();
    let answered = signed_in(&passwords(), &book, &held, ADA, "another password");
    assert_eq!(answered.unwrap_err(), SignInRefusal::Credentials);
    assert!(!drained(&held.random));
    // A source with nothing to give changes no answer.
    let dry = Ports {
        random: FakeRandom::of(Vec::new()),
        ..Ports::seeded(1)
    };
    let answered = signed_in(&passwords(), &book, &dry, "nobody@example.test", GOOD);
    assert_eq!(answered.unwrap_err(), SignInRefusal::Credentials);
}

#[test]
fn a_password_longer_than_one_is_here_is_nobodys_and_is_not_hashed() {
    let bounded = passwords().lengths(8, 16);
    let book =
        Book::holding(Account::new("u0", ADA).password(hashed(CHEAP, "a password of 23 bytes!")));
    for address in [ADA, "nobody@example.test"] {
        let held = Ports {
            random: FakeRandom::of(vec![1; 16]),
            ..Ports::seeded(1)
        };
        let answered = signed_in(&bounded, &book, &held, address, "a password of 23 bytes!");
        assert_eq!(answered.unwrap_err(), SignInRefusal::Credentials);
        assert!(!drained(&held.random), "{address}");
    }
    // At its most bytes it is checked as any other.
    let book = Book::holding(Account::new("u0", ADA).password(hashed(CHEAP, "sixteen bytes ok")));
    let held = Ports::seeded(1);
    assert!(signed_in(&bounded, &book, &held, ADA, "sixteen bytes ok").is_ok());
}

#[test]
fn an_address_is_let_five_guesses_at_once_and_one_more_a_minute() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // However the address is written, its guesses are counted as one's.
    for address in [ADA, "ADA@example.test", " ada@example.test", ADA, ADA] {
        let answered = signed_in(&passwords(), &book, &held, address, "a wrong one");
        assert_eq!(answered.unwrap_err(), SignInRefusal::Credentials);
    }
    // The sixth is refused, right as it is, and begins no session.
    let throttled = SignInRefusal::Throttled {
        wait: Some(Duration::from_mins(1)),
    };
    let answered = signed_in(&passwords(), &book, &held, ADA, GOOD);
    assert_eq!(answered.unwrap_err(), throttled);
    assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
    // Another address is counted apart, with or without an account.
    let other = signed_in(&passwords(), &book, &held, "bo@example.test", GOOD);
    assert_eq!(other.unwrap_err(), SignInRefusal::Credentials);
    // A second short of the minute it is refused still, and at it let in.
    held.later(59);
    let answered = signed_in(&passwords(), &book, &held, ADA, GOOD);
    assert_eq!(
        answered.unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(1))
        }
    );
    held.later(1);
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
}

#[test]
fn a_right_password_is_counted_as_a_wrong_one_is() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let two = passwords().guesses(Rate::every(Duration::from_secs(30)).burst(2));
    assert!(signed_in(&two, &book, &held, ADA, GOOD).is_ok());
    assert!(signed_in(&two, &book, &held, ADA, GOOD).is_ok());
    assert_eq!(
        signed_in(&two, &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(30))
        }
    );
    // Its mails are counted apart from its guesses.
    let sender = Recorded::new();
    assert_eq!(
        run(two.forgot(&ports(&book, &held), &sender, ADA, None)),
        Ok(())
    );
}

#[test]
fn an_address_is_let_three_mails_at_once_and_one_more_every_ten_minutes() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    let ask = || run(passwords().forgot(&ports(&book, &held), &sender, ADA, None));
    // An account asked for, a reset and a verification are counted as one.
    registered(&book, &held, ADA, GOOD);
    assert_eq!(ask(), Ok(()));
    assert_eq!(
        run(passwords().verification(&ports(&book, &held), &sender, "u0")),
        Ok(())
    );
    let throttled = Err(SignInRefusal::Throttled {
        wait: Some(Duration::from_mins(10)),
    });
    assert_eq!(ask(), throttled);
    assert_eq!(
        run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)),
        throttled
    );
    assert_eq!(
        run(passwords().verification(&ports(&book, &held), &sender, "u0")),
        throttled
    );
    assert_eq!(sender.sent().len(), 2);
    // Its guesses are counted apart from its mails.
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    held.later(600);
    assert_eq!(ask(), Ok(()));
    // The application names another rate.
    let one = passwords().mails(Rate::every(Duration::from_secs(5)).burst(1));
    let (book, held) = fresh();
    assert_eq!(
        run(one.forgot(&ports(&book, &held), &sender, ADA, None)),
        Ok(())
    );
    assert_eq!(
        run(one.forgot(&ports(&book, &held), &sender, ADA, None)),
        Err(SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(5))
        })
    );
}

#[test]
fn a_limit_is_kept_below_the_prefix_by_the_hash_of_who_it_counts() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let mut limits = keys(&held, &["auth", "limit"]);
    limits.sort();
    let hash = Hash::of("address ada@example.test").hex();
    let key = |limit: &str| {
        vec![
            "auth".to_owned(),
            "limit".to_owned(),
            limit.to_owned(),
            hash.clone(),
        ]
    };
    assert_eq!(limits, [key("password-guess"), key("password-mail")]);
    // Below another prefix, nothing is kept below this one.
    let (book, held) = fresh();
    let mine = passwords().prefix("mine");
    let sender = Recorded::new();
    run(mine.register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    run(mine.forgot(&ports(&book, &held), &sender, ADA, None)).unwrap();
    signed_in(&mine, &book, &held, ADA, GOOD).unwrap();
    assert_eq!(keys(&held, &["mine", "limit"]).len(), 2);
    assert_eq!(keys(&held, &["mine", "password-reset"]).len(), 1);
    assert_eq!(keys(&held, &["mine", "address-verify"]).len(), 1);
    // The session is the application's `Sessions`' to place.
    assert_eq!(keys(&held, &["auth"]).len(), 1);
    assert_eq!(keys(&held, &["auth", "session"]).len(), 1);
}

#[test]
fn a_limit_that_cannot_be_counted_lets_nothing_through() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // The store does not answer.
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Store {
            failed: FailedKind::Unavailable
        }
    );
    // Every write loses to another request's.
    let losing = Losing(&held.kv);
    let ports = PasswordPorts {
        accounts: &book,
        kv: &losing,
        random: &held.random,
        clock: &held.clock,
    };
    assert_eq!(
        run(passwords().sign_in(
            &ports,
            &Sessions::new(),
            &HeaderMap::new(),
            "bo@example.test",
            &secret(GOOD),
            None
        ))
        .unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_secs(1))
        }
    );
    // Something else is kept where the address's count is.
    let key = vec![
        "auth".to_owned(),
        "limit".to_owned(),
        "password-guess".to_owned(),
        Hash::of("address cy@example.test").hex(),
    ];
    run(held.kv.set_if(&key, b"no count".to_vec(), None)).unwrap();
    assert_eq!(
        signed_in(&passwords(), &book, &held, "cy@example.test", GOOD).unwrap_err(),
        SignInRefusal::Store {
            failed: FailedKind::Refused
        }
    );
}

#[test]
fn an_unverified_address_is_refused_only_where_the_application_says_and_the_password_holds() {
    let (book, held) = fresh();
    let token = registered(&book, &held, ADA, GOOD);
    let strict = passwords().verified_only();
    assert_eq!(
        signed_in(&strict, &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Unverified
    );
    // Who does not hold the password is not told the address is unverified.
    assert_eq!(
        signed_in(&strict, &book, &held, ADA, "a wrong one").unwrap_err(),
        SignInRefusal::Credentials
    );
    assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
    run(strict.verify(&ports(&book, &held), &token, &secret(GOOD))).unwrap();
    assert!(signed_in(&strict, &book, &held, ADA, GOOD).is_ok());
}

#[test]
fn a_password_kept_another_way_is_hashed_again_as_its_holder_signs_in() {
    let book = Book::holding(Account::new("u0", ADA).password(hashed(OLDER, GOOD)));
    let held = Ports::seeded(1);
    // A wrong password keeps nothing.
    let wrong = signed_in(&passwords(), &book, &held, ADA, "a wrong one");
    assert_eq!(wrong.unwrap_err(), SignInRefusal::Credentials);
    assert_eq!(book.keeps.load(SeqCst), 0);
    // The right one is kept as the application hashes now.
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    assert_eq!(book.keeps.load(SeqCst), 1);
    let account = book.account("u0");
    let kept = PasswordHash::read(account.hash.as_ref().unwrap().expose()).unwrap();
    assert_eq!(kept.hashing(), CHEAP);
    assert!(kept.verifies(&secret(GOOD)));
    // One kept that way already is left as it is.
    let before = account.hash.clone();
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    assert_eq!(book.keeps.load(SeqCst), 1);
    assert_eq!(book.account("u0").hash, before);
}

#[test]
fn a_new_hash_that_could_not_be_kept_does_not_undo_the_sign_in() {
    let book = Book::holding(Account::new("u0", ADA).password(hashed(OLDER, GOOD)));
    let held = Ports::seeded(1);
    book.unwritten.store(true, SeqCst);
    let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    assert_eq!(started.session().subject(), "u0");
    assert_eq!(book.keeps.load(SeqCst), 0);
    // With no salt to draw, no hash is made, and no id either.
    book.unwritten.store(false, SeqCst);
    let dry = Ports {
        random: FakeRandom::of(Vec::new()),
        ..Ports::seeded(1)
    };
    assert_eq!(
        signed_in(&passwords(), &book, &dry, ADA, GOOD).unwrap_err(),
        SignInRefusal::Unrandom
    );
    assert_eq!(book.keeps.load(SeqCst), 0);
}

#[test]
fn a_kept_hash_that_cannot_be_read_is_the_application_s_to_mend() {
    let book = Book::holding(Account::new("u0", ADA).password(secret("not a hash")));
    let held = Ports::seeded(1);
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Setting {
            what: "account's kept password"
        }
    );
}

#[test]
fn a_password_is_changed_by_who_knows_it_and_the_session_begun_again() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let before = carrying(started.cookie());
    let rotated = changed(
        &passwords(),
        &book,
        &held,
        &started,
        (GOOD, "a new password"),
    );
    let rotated = rotated.unwrap();
    assert_eq!(rotated.session().subject(), "u0");
    // A copy of the cookie taken before is of no use.
    assert_eq!(loaded(&held, &before), Err(SignInRefusal::NoSession));
    assert!(
        loaded(&held, &carrying(rotated.cookie()))
            .unwrap()
            .is_some()
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap_err(),
        SignInRefusal::Credentials
    );
}

#[test]
fn a_changed_password_ends_every_other_session_of_the_account() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    registered(&book, &held, "bo@example.test", GOOD);
    let here = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let there = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let other = signed_in(&passwords(), &book, &held, "bo@example.test", GOOD).unwrap();
    let kept = changed(&passwords(), &book, &held, &here, (GOOD, "a new password")).unwrap();
    for ended in [&here, &there] {
        assert_eq!(
            loaded(&held, &carrying(ended.cookie())),
            Err(SignInRefusal::NoSession)
        );
    }
    let found = loaded(&held, &carrying(kept.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(kept.session()));
    assert!(loaded(&held, &carrying(other.cookie())).unwrap().is_some());
    assert_eq!(
        epoch(&held, "u0"),
        Some(format!(r#"{{"epoch":1,"ended":{NOW}}}"#))
    );
    assert_eq!(epoch(&held, "u1"), None);
    // A session ended since it was found signs nobody in again: whoever
    // holds it and knew the password changed it, and is signed out still, as
    // every session begun under the password before is.
    let stale = changed(
        &passwords(),
        &book,
        &held,
        &there,
        ("a new password", "yet another one"),
    );
    assert_eq!(stale.unwrap_err(), SignInRefusal::NoSession);
    assert_eq!(
        loaded(&held, &carrying(kept.cookie())),
        Err(SignInRefusal::NoSession)
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "yet another one").is_ok());
}

/// The account's sessions are all ended while its password is changed, and
/// somebody signs in with the old one before the new one is kept.
#[test]
fn a_changed_password_leaves_no_session_begun_with_the_old_one_beside_it() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let here = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let sessions = Sessions::new();
    let begun = Mutex::new(HeaderMap::new());
    let signs_in = || {
        run(sessions.end_all(&*held.kv, &held.clock, "u0")).unwrap();
        let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
        *begun.lock().unwrap() = carrying(started.cookie());
    };
    let beside = Beside::keeping(&book, &signs_in);
    let (current, new) = (secret(GOOD), secret("a new password"));
    let changed = run(passwords().change(
        &ports(&beside, &held),
        &Recorded::new(),
        &sessions,
        here.session(),
        &current,
        &new,
    ));
    assert_eq!(changed.unwrap_err(), SignInRefusal::NoSession);
    assert_eq!(
        loaded(&held, &begun.lock().unwrap()),
        Err(SignInRefusal::NoSession)
    );
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
}

/// Somebody signs out in one tab while the password is changed in another.
#[test]
fn a_changed_password_begins_no_session_that_was_signed_out_of_meanwhile() {
    for kind in ["session-epoch", "session"] {
        let (book, held) = fresh();
        registered(&book, &held, ADA, GOOD);
        let here = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
        let there = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
        let between = Between::signing_out(&held, kind, here.session());
        let ports = PasswordPorts {
            accounts: &book,
            kv: &between,
            random: &held.random,
            clock: &held.clock,
        };
        let (current, new) = (secret(GOOD), secret("a new password"));
        let changed = run(passwords().change(
            &ports,
            &Recorded::new(),
            &Sessions::new(),
            here.session(),
            &current,
            &new,
        ));
        assert_eq!(changed.unwrap_err(), SignInRefusal::NoSession, "{kind}");
        assert_eq!(keys(&held, &["auth", "session"]).len(), 1, "{kind}");
        for browser in [&here, &there] {
            let found = loaded(&held, &carrying(browser.cookie()));
            assert_eq!(found, Err(SignInRefusal::NoSession), "{kind}");
        }
        // The password is the new one.
        assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    }
}

#[test]
fn a_changed_password_whose_sessions_could_not_be_ended_says_so() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let here = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let failing = Failing::after(&held.kv, "session-epoch", 0);
    let ports = PasswordPorts {
        accounts: &book,
        kv: &failing,
        random: &held.random,
        clock: &held.clock,
    };
    let (current, new) = (secret(GOOD), secret("a new password"));
    let sessions = Sessions::new();
    let unended = run(passwords().change(
        &ports,
        &Recorded::new(),
        &sessions,
        here.session(),
        &current,
        &new,
    ));
    assert_eq!(
        unended.unwrap_err(),
        SignInRefusal::Store {
            failed: FailedKind::Unavailable
        }
    );
    // The password is the new one, and whoever changed it is signed in
    // as they were.
    assert!(signed_in(&passwords(), &book, &held, ADA, "a new password").is_ok());
    let found = loaded(&held, &carrying(here.cookie())).unwrap();
    assert_eq!(found.as_ref(), Some(here.session()));
}

#[test]
fn a_password_is_not_changed_by_who_does_not_know_it() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let browser = carrying(started.cookie());
    let kept = book.account("u0").hash;
    let refused = changed(
        &passwords(),
        &book,
        &held,
        &started,
        ("a wrong one", "a new password"),
    );
    assert_eq!(refused.unwrap_err(), SignInRefusal::Credentials);
    // A new password that is none is refused before the old is tried.
    let short = changed(
        &passwords(),
        &book,
        &held,
        &started,
        ("a wrong one", "short"),
    );
    assert_eq!(short.unwrap_err(), SignInRefusal::PasswordShort);
    // The accounts could not keep it: the session stays as it was.
    book.unwritten.store(true, SeqCst);
    let unkept = changed(
        &passwords(),
        &book,
        &held,
        &started,
        (GOOD, "a new password"),
    );
    assert_eq!(unkept.unwrap_err(), SignInRefusal::Accounts);
    book.unwritten.store(false, SeqCst);
    book.unread.store(true, SeqCst);
    let unread = changed(
        &passwords(),
        &book,
        &held,
        &started,
        (GOOD, "a new password"),
    );
    assert_eq!(unread.unwrap_err(), SignInRefusal::Accounts);
    book.unread.store(false, SeqCst);
    assert_eq!(book.account("u0").hash, kept);
    assert!(loaded(&held, &browser).unwrap().is_some());
    // An account that is gone has no password to know.
    book.remove("u0");
    let gone = changed(
        &passwords(),
        &book,
        &held,
        &started,
        (GOOD, "a new password"),
    );
    assert_eq!(gone.unwrap_err(), SignInRefusal::Credentials);
}

#[test]
fn a_session_does_not_let_its_holder_guess_at_the_password() {
    // The account's subject reads as its address does.
    let book = Book::holding(Account::new(ADA, ADA).password(hashed(CHEAP, GOOD)));
    let held = Ports::seeded(1);
    let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    // The sign-in was a guess at the address, and none at the account.
    for _ in 0..5 {
        let refused = changed(
            &passwords(),
            &book,
            &held,
            &started,
            ("a wrong one", "a new password"),
        );
        assert_eq!(refused.unwrap_err(), SignInRefusal::Credentials);
    }
    let sixth = changed(
        &passwords(),
        &book,
        &held,
        &started,
        (GOOD, "a new password"),
    );
    assert_eq!(
        sixth.unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_mins(1))
        }
    );
    // Another account's guesses are its own: who knows its password
    // changes it.
    let bo = Account::new("u1", "bo@example.test").password(hashed(CHEAP, GOOD));
    book.accounts.lock().unwrap().push(bo);
    let other = signed_in(&passwords(), &book, &held, "bo@example.test", GOOD).unwrap();
    let other = changed(&passwords(), &book, &held, &other, (GOOD, "a new password"));
    assert!(other.is_ok());
    // Each is counted by the hash of its subject, marked as one.
    let counted = keys(&held, &["auth", "limit", "password-guess"]);
    for subject in ["subject ada@example.test", "subject u1"] {
        let hash = Hash::of(subject).hex();
        assert!(counted.iter().any(|key| key.last() == Some(&hash)));
    }
    // The address's own guesses are counted apart: four are left of five.
    for _ in 0..4 {
        assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    }
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_err());
}

/// The clients the client tests name, each by its address.
const CLIENTS: [&str; 8] = [
    "192.0.2.1",
    "192.0.2.2",
    "192.0.2.3",
    "192.0.2.4",
    "192.0.2.5",
    "192.0.2.6",
    "192.0.2.7",
    "192.0.2.8",
];

/// What proving `password` for `address` from `client` answers.
fn proven_from(
    passwords: &Passwords,
    held: (&Book, &Ports),
    address: &str,
    password: &str,
    client: Option<&str>,
) -> Result<Proven, SignInRefusal> {
    let ports = ports(held.0, held.1);
    run(passwords.prove(&ports, &Sessions::new(), address, &secret(password), client))
}

#[test]
fn a_client_is_let_ten_tries_at_once_and_one_more_a_minute_at_any_address() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    let at = |number: usize| format!("p{number}@example.test");
    let client = Some(CLIENTS[0]);
    let prove = |number: usize, client: Option<&str>| {
        proven_from(&passwords(), (&book, &held), &at(number), GOOD, client)
    };
    let register = |number: usize| {
        let ports = ports(&book, &held);
        run(passwords().register(&ports, &sender, &at(number), &secret(GOOD), client))
    };
    let forgot =
        |number: usize| run(passwords().forgot(&ports(&book, &held), &sender, &at(number), client));
    // One password tried at many addresses, accounts asked for and resets
    // asked for are counted together, each at an address of its own.
    for number in 0..5 {
        assert_eq!(
            prove(number, client).unwrap_err(),
            SignInRefusal::Credentials
        );
    }
    for number in 5..8 {
        assert_eq!(register(number), Ok(()), "{number}");
    }
    for number in 8..10 {
        assert_eq!(forgot(number), Ok(()), "{number}");
    }
    let throttled = SignInRefusal::Throttled {
        wait: Some(Duration::from_mins(1)),
    };
    assert_eq!(prove(10, client).unwrap_err(), throttled);
    assert_eq!(register(11), Err(throttled.clone()));
    assert_eq!(forgot(12), Err(throttled.clone()));
    let (sessions, none) = (Sessions::new(), HeaderMap::new());
    let ports = ports(&book, &held);
    let (passwords, address, password) = (passwords(), at(13), secret(GOOD));
    let signing_in = passwords.sign_in(&ports, &sessions, &none, &address, &password, client);
    assert_eq!(run(signing_in).unwrap_err(), throttled);
    // Another client is counted apart, and so is a request of no client.
    assert_eq!(
        prove(14, Some(CLIENTS[1])).unwrap_err(),
        SignInRefusal::Credentials
    );
    assert_eq!(prove(15, None).unwrap_err(), SignInRefusal::Credentials);
    held.later(60);
    assert_eq!(prove(16, client).unwrap_err(), SignInRefusal::Credentials);
}

#[test]
fn a_client_past_its_limit_uses_up_no_address_s_guesses() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let two = passwords().clients(Rate::every(Duration::from_secs(30)).burst(2));
    let from = |address: &str, client: Option<&str>| {
        proven_from(&two, (&book, &held), address, GOOD, client)
    };
    assert!(from("a@example.test", Some(CLIENTS[0])).is_err());
    assert!(from("b@example.test", Some(CLIENTS[0])).is_err());
    // Refused for its client, the address is not counted: its five
    // guesses are there still, for five other clients, and no sixth.
    for _ in 0..5 {
        assert_eq!(
            from(ADA, Some(CLIENTS[0])).unwrap_err(),
            SignInRefusal::Throttled {
                wait: Some(Duration::from_secs(30))
            }
        );
    }
    for client in &CLIENTS[1..6] {
        assert_eq!(
            from(ADA, Some(*client)).unwrap().subject(),
            "u0",
            "{client}"
        );
    }
    assert_eq!(
        from(ADA, Some(CLIENTS[6])).unwrap_err(),
        SignInRefusal::Throttled {
            wait: Some(Duration::from_mins(1))
        }
    );
    // A request whose host names no client is held to its address alone.
    for address in ["c@example.test", "d@example.test", "e@example.test"] {
        assert_eq!(from(address, None).unwrap_err(), SignInRefusal::Credentials);
    }
}

#[test]
fn a_client_is_counted_below_the_prefix_by_the_hash_of_its_address() {
    let (book, held) = fresh();
    let proven = proven_from(&passwords(), (&book, &held), ADA, GOOD, Some(CLIENTS[0]));
    assert_eq!(proven.unwrap_err(), SignInRefusal::Credentials);
    let key = |limit: &str, counted: &str| {
        vec![
            "auth".to_owned(),
            "limit".to_owned(),
            limit.to_owned(),
            Hash::of(counted).hex(),
        ]
    };
    let mut limits = keys(&held, &["auth", "limit"]);
    limits.sort();
    assert_eq!(
        limits,
        [
            key("password-client", "client 192.0.2.1"),
            key("password-guess", "address ada@example.test"),
        ]
    );
}
