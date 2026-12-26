//! An app enrolled, its codes renewed, and the factor turned off.

use super::*;

/// What confirming `session`'s enrolment by `code` answers.
fn confirmed(
    desk: &Desk,
    session: &Session,
    code: &Secret<String>,
) -> Result<Enrolled, SignInRefusal> {
    run(desk.factor.confirm(&desk.ports(), session, code))
}

/// The secret an enrolment of `session`'s account shows.
fn shown(desk: &Desk, session: &Session) -> Totp {
    let enrolling = run(desk.factor.enrol(&desk.ports(), session, "ada")).unwrap();
    Totp::from_base32(enrolling.secret().expose()).unwrap()
}

/// Whether a sign-in to [`ADA`] asks for a second factor.
fn asks(desk: &Desk) -> bool {
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    matches!(step, SignInStep::Half(_))
}

#[test]
fn an_app_is_no_factor_until_a_first_code_of_it_was_given() {
    let desk = Desk::fresh();
    let started = desk.session(ADA);
    let session = started.session();
    let enrolling = run(desk
        .factor
        .enrol(&desk.ports(), session, "ada@example.test"))
    .unwrap();
    let secret = enrolling.secret().expose();
    assert_eq!(
        enrolling.uri().expose(),
        &format!(
            "otpauth://totp/Notes:ada%40example.test?secret={secret}\
             &issuer=Notes&algorithm=SHA1&digits=6&period=30"
        )
    );
    let totp = Totp::from_base32(secret).unwrap();
    assert!(!asks(&desk));
    let wrong = confirmed(&desk, session, &typed("no")).unwrap_err();
    assert_eq!(wrong, SignInRefusal::SecondFactor);
    assert!(!asks(&desk));
    let enrolled = confirmed(&desk, session, &desk.code(&totp, 0)).unwrap();
    assert!(asks(&desk));
    assert_eq!(enrolled.codes().codes().len(), RECOVERY_CODES);
    assert_eq!(desk.kept().unwrap().recovery_left(), RECOVERY_CODES);
    // The session goes on under an id of its own.
    let old = loaded(&desk.held, &carrying(started.cookie()));
    assert_eq!(old, Err(SignInRefusal::NoSession));
    let new = loaded(&desk.held, &carrying(enrolled.started().cookie()));
    assert_eq!(new.unwrap().unwrap().subject(), ADA);
    // Its first code enrols once.
    let again = confirmed(&desk, enrolled.started().session(), &desk.code(&totp, 1));
    assert_eq!(again.unwrap_err(), SignInRefusal::NoFactor);
}

#[test]
fn an_enrolment_waits_ten_minutes_for_its_first_code() {
    for (later, held) in [(599, true), (600, false)] {
        let desk = Desk::fresh();
        let started = desk.session(ADA);
        let totp = shown(&desk, started.session());
        desk.held.later(later);
        let answered = confirmed(&desk, started.session(), &desk.code(&totp, 0));
        let refused = (!held).then_some(SignInRefusal::NoFactor);
        assert_eq!(answered.err(), refused, "{later}");
    }
}

#[test]
fn an_enrolment_begun_again_shows_another_secret_and_takes_no_code_of_the_first() {
    let desk = Desk::fresh();
    let started = desk.session(ADA);
    let (first, second) = (
        shown(&desk, started.session()),
        shown(&desk, started.session()),
    );
    let refused = confirmed(&desk, started.session(), &desk.code(&first, 0));
    assert_eq!(refused.unwrap_err(), SignInRefusal::SecondFactor);
    assert!(confirmed(&desk, started.session(), &desk.code(&second, 0)).is_ok());
}

#[test]
fn an_app_enrolled_before_stands_until_the_next_gave_its_first_code() {
    let (desk, old, codes) = Desk::enrolled();
    let started = desk.session(ADA);
    let new = shown(&desk, started.session());
    assert!(desk.answer(&desk.half(), &desk.code(&old, 0)).is_ok());
    desk.held.later(30);
    confirmed(&desk, started.session(), &desk.code(&new, 0)).unwrap();
    desk.held.later(30);
    let browser = desk.half();
    assert!(desk.answer(&browser, &desk.code(&old, 0)).is_err());
    assert!(desk.recover(&browser, &codes[0]).is_err());
    assert!(desk.answer(&browser, &desk.code(&new, 0)).is_ok());
}

#[test]
fn another_account_s_enrolment_is_none_of_a_session_s() {
    let desk = Desk::fresh();
    let (ada, bo) = (desk.session(ADA), desk.session("account-8"));
    let totp = shown(&desk, ada.session());
    let refused = confirmed(&desk, bo.session(), &desk.code(&totp, 0));
    assert_eq!(refused.unwrap_err(), SignInRefusal::NoFactor);
    assert!(confirmed(&desk, ada.session(), &desk.code(&totp, 0)).is_ok());
}

#[test]
fn of_two_first_codes_at_once_one_is_shown_the_recovery_codes() {
    let desk = Desk::fresh();
    let started = desk.session(ADA);
    let totp = shown(&desk, started.session());
    let crowded = Crowded::of(&desk.held.kv, "second-factor-enrolment", 1);
    let ports = desk.over(&crowded);
    let code = desk.code(&totp, 0);
    let lost = desk.factor.confirm(&ports, started.session(), &code);
    assert_eq!(run(lost).unwrap_err(), SignInRefusal::NoFactor);
    assert!(!asks(&desk));
}

#[test]
fn a_change_to_the_factor_asks_for_a_sign_in_of_just_now() {
    let (mut desk, ..) = Desk::enrolled();
    let started = desk.session(ADA);
    let session = started.session();
    desk.held.later(600);
    let refused = |desk: &Desk| {
        let ports = desk.ports();
        [
            run(desk.factor.enrol(&ports, session, "ada")).err(),
            run(desk.factor.renew(&ports, session)).err(),
            run(desk.factor.turn_off(&ports, session)).err(),
        ]
    };
    let stale = Some(SignInRefusal::NotFresh);
    assert_eq!(refused(&desk), [stale.clone(), stale.clone(), stale]);
    assert!(asks(&desk), "and changes nothing");
    desk.factor = desk.factor.fresh(Duration::from_secs(601));
    assert_eq!(refused(&desk), [None, None, None]);
    assert!(!asks(&desk));
}

/// A password reset, or a sign-out, while a request of the session is under
/// way: whoever held it neither locks the account with an app of theirs nor
/// takes its own away.
#[test]
fn a_session_ended_meanwhile_changes_nothing_of_the_factor() {
    for reset in [true, false] {
        let (desk, ..) = Desk::enrolled();
        let started = desk.session(ADA);
        let session = started.session();
        let app = shown(&desk, session);
        let before = desk.record("second-factor");
        let (kv, clock) = (&*desk.held.kv, &desk.held.clock);
        if reset {
            run(desk.sessions.end_all(kv, clock, ADA)).unwrap();
        } else {
            run(desk.sessions.end(kv, session)).unwrap();
        }
        desk.told.last();
        let ports = desk.ports();
        let refused = [
            confirmed(&desk, session, &desk.code(&app, 0)).err(),
            run(desk.factor.renew(&ports, session)).err(),
            run(desk.factor.turn_off(&ports, session)).err(),
        ];
        assert_eq!(refused, [const { Some(SignInRefusal::NoSession) }; 3]);
        assert_eq!(desk.record("second-factor"), before, "{reset}");
        assert_eq!(desk.told.sent(), Vec::<Notice>::new(), "{reset}");
    }
}

#[test]
fn the_last_second_of_a_fresh_sign_in_is_fresh() {
    let (desk, ..) = Desk::enrolled();
    let started = desk.session(ADA);
    desk.held.later(599);
    assert!(run(desk.factor.renew(&desk.ports(), started.session())).is_ok());
}

#[test]
fn a_factor_turned_off_is_gone_with_its_codes_and_the_session_goes_on() {
    let (desk, ..) = Desk::enrolled();
    let started = desk.session(ADA);
    let off = run(desk.factor.turn_off(&desk.ports(), started.session())).unwrap();
    assert_eq!(desk.kept(), None);
    let old = loaded(&desk.held, &carrying(started.cookie()));
    assert_eq!(old, Err(SignInRefusal::NoSession));
    let new = loaded(&desk.held, &carrying(off.cookie())).unwrap();
    assert_eq!(new.unwrap().subject(), ADA);
}

#[test]
fn new_recovery_codes_are_the_only_ones_that_hold() {
    let (desk, _, old) = Desk::enrolled();
    let started = desk.session(ADA);
    desk.recover(&desk.half(), &old[0]).unwrap();
    let new = run(desk.factor.renew(&desk.ports(), started.session())).unwrap();
    assert_eq!(desk.kept().unwrap().recovery_left(), RECOVERY_CODES);
    let browser = desk.half();
    assert!(desk.recover(&browser, &old[1]).is_err());
    assert!(desk.recover(&browser, new.codes()[1].expose()).is_ok());
    let nobody = desk.session("account-8");
    let refused = run(desk.factor.renew(&desk.ports(), nobody.session()));
    assert_eq!(refused.unwrap_err(), SignInRefusal::NoFactor);
}

#[test]
fn what_other_requests_keep_writing_is_refused_and_never_said_to_be_done() {
    for (busy, holds) in [(2, true), (3, false)] {
        let (desk, ..) = Desk::enrolled();
        let started = desk.session(ADA);
        let session = started.session();
        shown(&desk, session);
        let refused = (!holds).then_some(DOWN);
        let crowding = |kind, reads| Crowded::of(&desk.held.kv, kind, reads);
        let kv = crowding("second-factor-enrolment", busy);
        let enrolled = run(desk.factor.enrol(&desk.over(&kv), session, "ada"));
        assert_eq!(enrolled.err(), refused, "{busy}");
        let kv = crowding("second-factor", busy);
        let renewed = run(desk.factor.renew(&desk.over(&kv), session));
        assert_eq!(renewed.err(), refused, "{busy}");
        // Whether there is one to turn off is read first.
        let kv = crowding("second-factor", busy + 1);
        let off = run(desk.factor.turn_off(&desk.over(&kv), session));
        assert_eq!(off.err(), refused, "{busy}");
        assert_eq!(desk.kept().is_none(), holds, "{busy}");
    }
}
