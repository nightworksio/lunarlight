//! A link followed: what opens, what is refused, and what is kept of it.

use super::*;
use crate::testing::resetting;

#[test]
fn a_link_that_can_no_longer_be_used_is_refused_by_its_reason_for_the_log() {
    let held = fresh();
    let ours = signing("link-1");
    let forged = Signing::hmac(
        "link-1",
        lunarlight_crypto::SharedKey::new(Secret::named("OTHER", vec![9; 32])).unwrap(),
    )
    .unwrap();
    let cases = [
        ("abc".to_owned(), Unusable::Refused(Kind::Malformed)),
        (String::new(), Unusable::Refused(Kind::Malformed)),
        (
            minted(&held, &forged, MAGIC_PURPOSE, Some(ACCOUNT)),
            Unusable::Refused(Kind::BadSignature),
        ),
        (
            minted(&held, &signing("link-2"), MAGIC_PURPOSE, Some(ACCOUNT)),
            Unusable::Refused(Kind::UnknownKey),
        ),
        // A bearer token of the application's opens nothing here.
        (
            minted(&held, &ours, "api", Some(ACCOUNT)),
            Unusable::Refused(Kind::WrongPurpose),
        ),
        (minted(&held, &ours, MAGIC_PURPOSE, None), Unusable::Nobody),
    ];
    for (token, reason) in cases {
        let name = reason.name();
        assert_eq!(opened(&links(), &held, &token), unusable(reason), "{name}");
        assert_eq!(checked(&links(), &held, &token), unusable(reason), "{name}");
    }
    // Nothing was spent, and nobody signed in.
    assert_eq!(keys(&held, &[]), Vec::<Vec<String>>::new());
    // One made as a link is, by the application's own key, was sent to
    // nobody, and one that was sent opens.
    let unsent = minted(&held, &ours, MAGIC_PURPOSE, Some(ACCOUNT));
    assert_eq!(opened(&links(), &held, &unsent), refused(Kind::AlreadyUsed));
    let good = sent(&links(), &held);
    assert_eq!(opened(&links(), &held, &good), Ok(ACCOUNT.to_owned()));
}

#[test]
fn whoever_followed_a_link_is_told_the_same_whatever_the_reason() {
    let reasons = [
        Unusable::Refused(Kind::Malformed),
        Unusable::Refused(Kind::BadSignature),
        Unusable::Refused(Kind::WrongPurpose),
        Unusable::Refused(Kind::Expired),
        Unusable::Refused(Kind::AlreadyUsed),
        Unusable::Ended,
        Unusable::Left,
        Unusable::Nobody,
    ];
    assert_eq!(
        reasons.map(Unusable::name),
        [
            "malformed",
            "bad_signature",
            "wrong_purpose",
            "expired",
            "already_used",
            "ended",
            "left",
            "nobody"
        ]
    );
    for reason in reasons {
        let refusal = SignInRefusal::Link { reason };
        assert_eq!(refusal.kind(), "link");
        assert_eq!(refusal.to_string(), "the link can no longer be used");
        assert_eq!(
            refusal.explanation(),
            [
                "The link can no longer be used.",
                "The person is not signed in.",
                "Ask for a new link."
            ]
        );
        assert_eq!(refusal.status().as_u16(), 400);
        // The reason is the log's alone.
        assert_eq!(refusal.cause(), Some(reason.name()));
    }
}

#[test]
fn a_link_lasts_fifteen_minutes_and_a_minute_s_leeway_unless_the_application_says() {
    assert_eq!(MAGIC_LASTS.as_secs(), 900);
    assert_eq!(FEWEST_MAGIC_LASTS.as_secs(), 60);
    assert_eq!(MOST_MAGIC_LASTS.as_secs(), 3600);
    assert_eq!((MAGIC_PURPOSE, MAGIC_PARAMETER), ("magic-link", "token"));
    for (links, lasts) in [
        (links(), 900),
        (links().lasts(FEWEST_MAGIC_LASTS).unwrap(), 60),
        (links().lasts(MOST_MAGIC_LASTS).unwrap(), 3600),
    ] {
        let held = fresh();
        let (answer, notices) = asked(&links, &listed(), &held, ADA, None);
        assert_eq!(answer, Ok(()));
        let Some(Notice::SignIn { lasts: told, .. }) = notices.first() else {
            panic!("{notices:?}");
        };
        assert_eq!(*told, Duration::from_secs(lasts));
        let token = token_of(&notices[0]);
        // A second short of its time and the leeway it stands, and at it
        // it is over.
        held.later(lasts.saturating_add(59));
        assert_eq!(checked(&links, &held, &token), Ok(ACCOUNT.to_owned()));
        held.later(1);
        assert_eq!(checked(&links, &held, &token), refused(Kind::Expired));
        assert_eq!(opened(&links, &held, &token), refused(Kind::Expired));
    }
}

#[test]
fn a_lifetime_outside_a_minute_to_an_hour_is_the_applications_fault() {
    let instant = Duration::from_nanos(1);
    let outside = Err(SignInRefusal::Setting {
        what: "link's lifetime",
    });
    for (lasts, expected) in [
        (Duration::ZERO, outside.clone()),
        (FEWEST_MAGIC_LASTS.saturating_sub(instant), outside.clone()),
        (FEWEST_MAGIC_LASTS, Ok(())),
        (FEWEST_MAGIC_LASTS.saturating_add(instant), Ok(())),
        (MOST_MAGIC_LASTS.saturating_sub(instant), Ok(())),
        (MOST_MAGIC_LASTS, Ok(())),
        (MOST_MAGIC_LASTS.saturating_add(instant), outside.clone()),
        (Duration::MAX, outside),
    ] {
        assert_eq!(links().lasts(lasts).map(|_| ()), expected, "{lasts:?}");
    }
}

#[test]
fn a_link_of_before_its_subject_s_sessions_were_ended_opens_nothing() {
    let held = fresh();
    let end = |subject: &str| run(Sessions::new().end_all(&*held.kv, &held.clock, subject));
    let before = sent(&links(), &held);
    // Another subject's ending ends none of it.
    assert_eq!(end("account-8"), Ok(()));
    assert_eq!(checked(&links(), &held, &before), Ok(ACCOUNT.to_owned()));
    held.later(1);
    let same_second = sent(&links(), &held);
    assert_eq!(end(ACCOUNT), Ok(()));
    // One made a second before the ending, and one made in its second,
    // since nothing says which came first.
    for token in [&before, &same_second] {
        assert_eq!(checked(&links(), &held, token), unusable(Unusable::Ended));
        assert_eq!(opened(&links(), &held, token), unusable(Unusable::Ended));
    }
    // One made a second after opens.
    held.later(1);
    let after = sent(&links(), &held);
    assert_eq!(opened(&links(), &held, &after), Ok(ACCOUNT.to_owned()));
}

/// Whoever reads the mailbox a person left, or is given its address, is not
/// to be signed in as them by a link that was sent there.
#[test]
fn a_link_sent_to_an_address_its_subject_left_opens_nothing() {
    let held = fresh();
    let token = sent(&links(), &held);
    let left = Listed {
        known: vec![("ada@elsewhere.test", ACCOUNT.to_owned())],
        down: false,
    };
    for who in [&left, &listing("account-8")] {
        let refused = checked_by(&links(), who, &held, &token);
        assert_eq!(refused, unusable(Unusable::Left));
        let refused = begun_by(&links(), who, &held, &following(&token));
        assert_eq!(refused.map(|_| ()), unusable(Unusable::Left));
    }
    // Nothing was spent by that, nor where they did not answer.
    let down = Listed {
        down: true,
        ..listed()
    };
    let unanswered = begun_by(&links(), &down, &held, &following(&token));
    assert_eq!(unanswered.map(|_| ()), Err(SignInRefusal::Accounts));
    assert_eq!(opened(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
}

/// A subject may be made of the address itself, as a hash of it is.
#[test]
fn a_subject_found_by_its_address_alone_is_signed_in_by_its_link() {
    let held = fresh();
    let who = listing(&Hash::of(ADA).hex());
    let (answer, notices) = asked(&links(), &who, &held, ADA, None);
    assert_eq!(answer, Ok(()));
    let begun = begun_by(&links(), &who, &held, &following(&token_of(&notices[0])));
    assert_eq!(begun.unwrap().session().subject(), Hash::of(ADA).hex());
}

#[test]
fn what_is_kept_that_is_no_link_opens_nothing() {
    let held = fresh();
    let token = sent(&links(), &held);
    let key = keys(&held, &["auth", "magic-link"]).remove(0);
    for record in ["1800000960", "{}", r#"{"address":7}"#] {
        run(crate::kept::put_over(&*held.kv, &key, record)).unwrap();
        let refused = checked(&links(), &held, &token);
        assert_eq!(refused, self::refused(Kind::AlreadyUsed), "{record}");
    }
}

#[test]
fn opening_ends_the_session_the_browser_carried_and_begins_one_under_a_new_id() {
    let held = fresh();
    let first = begun(&links(), &held, &following(&sent(&links(), &held))).unwrap();
    let carried = carrying(first.cookie());
    let again = Followed::carrying(Secret::new(sent(&links(), &held)), &carried);
    let second = begun(&links(), &held, &again).unwrap();
    assert_ne!(
        second.cookie().value().expose(),
        first.cookie().value().expose()
    );
    assert_eq!(loaded(&held, &carried), Err(SignInRefusal::NoSession));
    let session = loaded(&held, &carrying(second.cookie())).unwrap().unwrap();
    assert_eq!(session.subject(), ACCOUNT);
    assert_eq!(keys(&held, &["auth", "session"]).len(), 1);
}

#[test]
fn a_link_followed_in_another_browser_than_asked_for_it_opens() {
    // The link is read from the address a browser asks for, whichever
    // browser, with whatever else its query holds.
    let held = fresh();
    let links = addressed_at("https://notes.example/in?next=%2Fnotes").unwrap();
    let (answer, notices) = asked(&links, &listed(), &held, ADA, Some(CLIENTS[1]));
    assert_eq!(answer, Ok(()));
    let letter = notices[0].letter().unwrap();
    let token = token_of(&notices[0]);
    let link = format!("https://notes.example/in?next=%2Fnotes&token={token}");
    assert_eq!(letter.link().expose(), &link);
    assert_eq!(letter.text().expose(), &format!("Follow {link}"));
    // The joint of its two parameters is escaped in the HTML part.
    let escaped = format!("https://notes.example/in?next=%2Fnotes&amp;token={token}");
    assert_eq!(
        letter.html().unwrap().expose(),
        &format!("<a href=\"{escaped}\">Sign in</a>")
    );
    let target: Uri = link.parse().unwrap();
    let elsewhere = Followed::new(&target, &HeaderMap::new());
    let started = begun(&links, &held, &elsewhere).unwrap();
    assert_eq!(started.session().subject(), ACCOUNT);
}

#[test]
fn an_address_that_names_no_token_or_two_carries_no_link() {
    let held = fresh();
    let token = sent(&links(), &held);
    for query in [
        String::new(),
        "?".to_owned(),
        "?next=%2Fnotes".to_owned(),
        format!("?xtoken={token}"),
        format!("?token={token}&token={token}"),
        format!("?token={token}&next=a&token=other"),
        "?token".to_owned(),
        "?token=".to_owned(),
    ] {
        let target: Uri = format!("https://notes.example/sign-in/link{query}")
            .parse()
            .unwrap();
        let followed = Followed::new(&target, &HeaderMap::new());
        assert_eq!(
            begun(&links(), &held, &followed).map(|_| ()),
            refused(Kind::Malformed),
            "{query}"
        );
    }
    // Named once, wherever it stands in the query, it is read.
    for query in [format!("?token={token}"), format!("?a=1&token={token}&b=2")] {
        let target: Uri = format!("/sign-in/link{query}").parse().unwrap();
        let followed = Followed::new(&target, &HeaderMap::new());
        let (who, crypto, sessions) = (listed(), crypto(), Sessions::new());
        let kv: &FakeKv = &held.kv;
        let ports = over(&who, kv, &crypto, &held);
        assert_eq!(
            run(links().check(&ports, &sessions, &followed)),
            Ok(ACCOUNT.to_owned()),
            "{query}"
        );
    }
}

#[test]
fn a_link_whose_session_could_not_be_begun_is_given_back() {
    let held = fresh();
    let token = sent(&links(), &held);
    let (who, crypto, sessions) = (listed(), crypto(), Sessions::new());
    let followed = following(&token);
    let down = Err(SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    });
    // The store fails as the link is spent: nothing is spent.
    let failing = failing_kv(&held.kv, "magic-link", 0);
    let ports = over(&who, &failing, &crypto, &held);
    let answer = run(links().open(&ports, &sessions, &followed));
    assert_eq!(answer.map(|_| ()), down);
    // The store fails as the session is written: the link is given back.
    let failing = failing_kv(&held.kv, "session", 0);
    let ports = over(&who, &failing, &crypto, &held);
    let answer = run(links().open(&ports, &sessions, &followed));
    assert_eq!(answer.map(|_| ()), down);
    assert_eq!(keys(&held, &["auth", "magic-link"]).len(), 1);
    // The store that failed shows what the store below it keeps, the
    // limit asking counted among it.
    let shown: Vec<Vec<String>> = run(failing.list(&[]))
        .unwrap()
        .into_iter()
        .map(|pair| pair.key)
        .collect();
    assert_eq!(shown, keys(&held, &[]));
    assert_ne!(shown, Vec::<Vec<String>>::new());
    assert_eq!(opened(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
    assert_eq!(opened(&links(), &held, &token), refused(Kind::AlreadyUsed));
}

#[test]
fn a_store_that_does_not_answer_opens_nothing() {
    let held = fresh();
    let token = sent(&links(), &held);
    let down = Err(SignInRefusal::Store {
        failed: FailedKind::Unavailable,
    });
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(checked(&links(), &held, &token), down);
    held.kv.fail_next(StoreError::unavailable("down"));
    assert_eq!(opened(&links(), &held, &token), down);
    assert_eq!(opened(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
}

#[test]
fn a_key_that_cannot_check_a_token_is_the_applications_fault() {
    let held = fresh();
    let token = sent(&links(), &held);
    let (who, sessions, followed) = (listed(), Sessions::new(), following(&token));
    let kv: &FakeKv = &held.kv;
    let refusing = FakeCrypto::refusing();
    let ports = over(&who, kv, &refusing, &held);
    let unchecked = Err(SignInRefusal::Setting {
        what: "link's keys",
    });
    let looked = run(links().check(&ports, &sessions, &followed));
    assert_eq!(looked.map(|_| ()), unchecked);
    let answer = run(links().open(&ports, &sessions, &followed));
    assert_eq!(answer.map(|_| ()), unchecked);
}

#[test]
fn a_link_proven_alone_is_spent_and_begins_no_session() {
    let held = fresh();
    let token = sent(&links(), &held);
    let (who, crypto, sessions) = (listed(), crypto(), Sessions::new());
    let prove = || {
        let kv: &FakeKv = &held.kv;
        let (ports, followed) = (over(&who, kv, &crypto, &held), following(&token));
        run(links().prove(&ports, &sessions, &followed))
    };
    assert_eq!(prove().unwrap().subject(), ACCOUNT);
    assert_eq!(prove(), refused(Kind::AlreadyUsed));
    assert_eq!(keys(&held, &["auth", "session"]), Vec::<Vec<String>>::new());
}

#[test]
fn a_session_whose_password_was_reset_while_its_link_was_judged_is_ended() {
    let held = fresh();
    let token = sent(&links(), &held);
    let (who, crypto, sessions) = (listed(), crypto(), Sessions::new());
    // Whether the link stands was read, and it is about to be spent.
    let between = resetting(&held, "magic-link", ACCOUNT);
    let ports = over(&who, &between, &crypto, &held);
    let opened = run(links().open(&ports, &sessions, &following(&token))).unwrap();
    let found = loaded(&held, &carrying(opened.cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
    // And so it is where the link is proven alone.
    held.later(1);
    let token = sent(&links(), &held);
    let between = resetting(&held, "magic-link", ACCOUNT);
    let ports = over(&who, &between, &crypto, &held);
    let proven = run(links().prove(&ports, &sessions, &following(&token))).unwrap();
    let (kv, none) = (&*held.kv, HeaderMap::new());
    let begun = run(sessions.start(kv, &held.random, &held.clock, &none, &proven)).unwrap();
    let found = loaded(&held, &carrying(begun.cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn a_link_of_an_account_with_a_second_factor_opens_no_session_and_is_not_spent() {
    let held = fresh();
    let token = sent(&links(), &held);
    let factor = Sessions::new().factor_key(ACCOUNT);
    run(crate::kept::put_over(&*held.kv, &factor, "{}")).unwrap();
    let what = "sign-in, which asks for no second factor";
    let refused = opened(&links(), &held, &token);
    assert_eq!(refused, Err(SignInRefusal::Setting { what }));
    assert_eq!(checked(&links(), &held, &token), Ok(ACCOUNT.to_owned()));
}
