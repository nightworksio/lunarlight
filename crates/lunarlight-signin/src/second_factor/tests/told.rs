//! What a person is told of a change to their second factor.

use super::*;

/// The notice of `kind` that is sent to whoever signs in here.
fn notice(kind: &str) -> Notice {
    let address = MAIL.to_owned();
    match kind {
        "factor_on" => Notice::FactorOn { address },
        "factor_off" => Notice::FactorOff { address },
        "app_off" => Notice::AppOff { address },
        "recovery_codes" => Notice::RecoveryCodes { address },
        _ => Notice::RecoveryUsed { address },
    }
}

#[test]
fn a_person_is_told_of_each_change_and_of_a_recovery_code_used() {
    let desk = Desk::fresh();
    let (totp, codes) = desk.enrol(ADA);
    assert_eq!(desk.told.sent(), [notice("factor_on")]);
    desk.held.later(30);
    let kinds = || desk.told.sent().len();
    // A code of the app is no news, nor is a recovery code that is none.
    desk.answer(&desk.half(), &desk.code(&totp, 0)).unwrap();
    assert!(desk.recover(&desk.half(), "no").is_err());
    assert_eq!(kinds(), 1);
    desk.recover(&desk.half(), &codes[0]).unwrap();
    assert_eq!(desk.told.last(), Some(notice("recovery_used")));
    let owner = desk.session(ADA);
    run(desk.factor.renew(&desk.ports(), owner.session())).unwrap();
    assert_eq!(desk.told.last(), Some(notice("recovery_codes")));
    let off = run(desk.factor.turn_off(&desk.ports(), owner.session())).unwrap();
    assert_eq!(desk.told.last(), Some(notice("factor_off")));
    // There is nothing to turn off again.
    run(desk.factor.turn_off(&desk.ports(), off.session())).unwrap();
    assert_eq!(kinds(), 1);
}

#[test]
fn a_person_is_told_that_their_app_was_turned_off_by_whoever_had_their_password() {
    let (mut desk, totp, codes) = Desk::enrolled();
    assert_eq!(desk.told.last(), Some(notice("factor_on")));
    let many = Rate::every(Duration::from_secs(1)).burst(300);
    desk.factor = desk.factor.guesses(many);
    let browser = desk.half();
    let wrong = |desk: &Desk| desk.answer(&browser, &typed("no")).unwrap_err();
    for _ in 1..MOST_WRONG {
        assert_eq!(wrong(&desk), SignInRefusal::SecondFactor);
    }
    // A wrong recovery code turns nothing off.
    assert!(desk.recover(&browser, "no").is_err());
    assert_eq!(desk.told.sent(), Vec::<Notice>::new());
    // The last is not looked at where nobody could be told, right or wrong.
    desk.contacts = Reached(Err(Unkept));
    assert_eq!(wrong(&desk), SignInRefusal::Accounts);
    let right = desk.answer(&browser, &desk.code(&totp, 0));
    assert_eq!(right.unwrap_err(), SignInRefusal::Accounts);
    assert!(!desk.kept().unwrap().app_off());
    desk.contacts = Reached(Ok(Some(MAIL)));
    assert_eq!(wrong(&desk), SignInRefusal::SecondFactor);
    assert!(desk.kept().unwrap().app_off());
    assert_eq!(desk.told.sent(), [notice("app_off")]);
    // Those tried after it say nothing more.
    assert_eq!(wrong(&desk), SignInRefusal::Throttled { wait: None });
    assert_eq!(desk.told.sent().len(), 1);
    // The last turns nothing off where it holds.
    desk.recover(&browser, &codes[0]).unwrap();
    assert_eq!(desk.told.last(), Some(notice("recovery_used")));
    let browser = desk.half();
    for _ in 1..MOST_WRONG {
        assert!(desk.answer(&browser, &typed("no")).is_err());
    }
    desk.answer(&browser, &desk.code(&totp, 0)).unwrap();
    assert_eq!(desk.told.sent(), [notice("app_off")]);
}

#[test]
fn a_change_is_not_made_where_its_person_cannot_be_looked_up() {
    let (mut desk, totp, codes) = Desk::enrolled();
    let owner = desk.session(ADA);
    let session = owner.session();
    let enrolling = run(desk.factor.enrol(&desk.ports(), session, "ada")).unwrap();
    let new = Totp::from_base32(enrolling.secret().expose()).unwrap();
    let browser = desk.half();
    let before = desk.record("second-factor");
    desk.contacts = Reached(Err(Unkept));
    let confirmed = run(desk
        .factor
        .confirm(&desk.ports(), session, &desk.code(&new, 0)));
    let refused = [
        confirmed.err(),
        run(desk.factor.renew(&desk.ports(), session)).err(),
        run(desk.factor.turn_off(&desk.ports(), session)).err(),
        desk.recover(&browser, &codes[0]).err(),
    ];
    assert_eq!(refused, [const { Some(SignInRefusal::Accounts) }; 4]);
    assert_eq!(desk.record("second-factor"), before);
    // A sign-in by the app tells nobody anything, and asks for nobody.
    assert!(desk.answer(&browser, &desk.code(&totp, 0)).is_ok());
}

#[test]
fn a_person_with_no_address_changes_their_factor_and_is_told_nothing() {
    let mut desk = Desk::fresh();
    desk.contacts = Reached(Ok(None));
    desk.enrol(ADA);
    let owner = desk.session(ADA);
    run(desk.factor.turn_off(&desk.ports(), owner.session())).unwrap();
    assert_eq!(desk.told.sent(), Vec::<Notice>::new());
}
