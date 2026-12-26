//! What is kept of a second factor, and what a setting or a port refuses.

use super::*;

/// The refusal of a setting of `what`.
fn setting(what: &'static str) -> SignInRefusal {
    SignInRefusal::Setting { what }
}

/// `value` kept at `key` in place of what is there.
fn kept_over(desk: &Desk, key: &[String], value: &str) {
    run(crate::kept::put_over(&*desk.held.kv, key, value)).unwrap();
}

#[test]
fn neither_the_secret_nor_a_code_is_in_the_store() {
    let (desk, totp, codes) = Desk::enrolled();
    let started = desk.session(ADA);
    let enrolling = run(desk.factor.enrol(&desk.ports(), started.session(), "ada")).unwrap();
    let secret = totp.base32().expose().clone();
    let first = codes[0].replace('-', "");
    for pair in run(desk.held.kv.list(&[])).unwrap() {
        let kept = String::from_utf8_lossy(&pair.value).into_owned();
        for hidden in [&secret, enrolling.secret().expose(), &codes[0], &first] {
            assert!(!kept.contains(hidden.as_str()), "{:?}", pair.key);
        }
    }
}

#[test]
fn a_secret_sealed_for_one_account_opens_for_no_other() {
    let (desk, totp, _) = Desk::enrolled();
    let adas = desk.record("second-factor");
    let bos = desk.sessions.factor_key("account-8");
    kept_over(&desk, &bos, &adas);
    let step = desk.begin(&HeaderMap::new(), "account-8").unwrap();
    let SignInStep::Half(half) = step else {
        panic!("the account has a record");
    };
    let refused = desk.answer(&carrying(half.cookie()), &desk.code(&totp, 0));
    assert_eq!(refused.unwrap_err(), setting(SEALING));
}

#[test]
fn a_key_that_was_replaced_opens_what_it_sealed_until_it_is_sealed_anew() {
    let (mut desk, totp, _) = Desk::enrolled();
    let sealed = |desk: &Desk| {
        let record = desk.record("second-factor");
        record.split(r#","step""#).next().unwrap().to_owned()
    };
    let before = sealed(&desk);
    desk.answer(&desk.half(), &desk.code(&totp, 0)).unwrap();
    assert_eq!(sealed(&desk), before, "sealed as it was under its key");
    desk.held.later(30);
    desk.factor = SecondFactor::new("Notes", key(8), Sessions::new()).unwrap();
    let refused = desk.answer(&desk.half(), &desk.code(&totp, 0));
    assert_eq!(refused.unwrap_err(), setting(SEALING));
    desk.factor = desk.factor.sealed_before(key(7)).unwrap();
    desk.answer(&desk.half(), &desk.code(&totp, 0)).unwrap();
    assert_ne!(sealed(&desk), before);
    // The old key is let go of.
    desk.held.later(30);
    desk.factor = SecondFactor::new("Notes", key(8), Sessions::new()).unwrap();
    assert!(desk.answer(&desk.half(), &desk.code(&totp, 0)).is_ok());
}

#[test]
fn a_record_that_cannot_be_read_lets_nobody_in() {
    let (desk, totp, _) = Desk::enrolled();
    let place = desk.sessions.factor_key(ADA);
    let started = desk.session(ADA);
    let mut garbled = vec!["{}".to_owned()];
    let whole = desk.record("second-factor");
    for (part, other) in [
        (r#""step":"#, r#""step":-"#),
        (r#""wrong":"#, r#""wrong":-1"#),
        (r#""sealed":""#, r#""sealed":"="#),
        ("sha256:", "sha1:"),
    ] {
        assert!(whole.contains(part), "{part}");
        garbled.push(whole.replacen(part, other, 1));
    }
    for record in garbled {
        kept_over(&desk, &place, &record);
        let refused = desk.answer(&desk.half(), &desk.code(&totp, 0));
        assert_eq!(refused.unwrap_err(), setting(KEPT), "{record}");
        let read = run(desk.factor.of(&*desk.held.kv, ADA));
        assert_eq!(read, Err(setting(KEPT)), "{record}");
        let renewed = run(desk.factor.renew(&desk.ports(), started.session()));
        assert_eq!(renewed.unwrap_err(), setting(KEPT), "{record}");
    }
    // One sealed as a secret is and holding none is no better.
    let sealing = Sealing::new(PURPOSE, ADA.as_bytes());
    let sealed = run(desk.sealer.seal(&key(7), sealing, b"no secret")).unwrap();
    let factor = Factor {
        sealed,
        ..Factor::kept(whole.as_bytes()).unwrap()
    };
    kept_over(&desk, &place, &factor.written());
    desk.held.later(3600);
    let refused = desk.answer(&desk.half(), &typed("no"));
    assert_eq!(refused.unwrap_err(), setting(KEPT));
}

#[test]
fn an_enrolment_or_a_half_sign_in_that_cannot_be_read_is_none() {
    let (desk, totp, _) = Desk::enrolled();
    let started = desk.session(ADA);
    let waits = desk.factor.pending.of_token(ADA);
    kept_over(&desk, &waits, r#"{"sealed":"AA"}"#);
    let refused = run(desk
        .factor
        .confirm(&desk.ports(), started.session(), &desk.code(&totp, 0)));
    assert_eq!(refused.unwrap_err(), SignInRefusal::NoFactor);
    let browser = desk.half();
    let half = keys(&desk.held, &["auth", "half-sign-in"]).remove(0);
    let until = NOW + 3600;
    kept_over(
        &desk,
        &half,
        &format!(r#"{{"subject":"{ADA}","expires":{until}}}"#),
    );
    assert_eq!(desk.waiting(&browser), Err(SignInRefusal::NoFlow));
}

#[test]
fn a_setting_that_cannot_be_used_is_refused_as_it_is_made() {
    for issuer in ["", "No:tes", &"a".repeat(129)] {
        let refused = SecondFactor::new(issuer, key(7), Sessions::new()).unwrap_err();
        assert_eq!(refused, setting(ISSUER), "{issuer}");
    }
    let short = || SharedKey::new(Secret::new(vec![7; 31])).unwrap();
    let refused = SecondFactor::new("Notes", short(), Sessions::new()).unwrap_err();
    assert_eq!(refused, setting(SEALING));
    let factor = SecondFactor::new("Notes", key(7), Sessions::new()).unwrap();
    let refused = factor.clone().sealed_before(short()).unwrap_err();
    assert_eq!(refused, setting(SEALING));
    let refused = factor.cookie("no good").unwrap_err();
    assert_eq!(refused, setting("flow's cookie"));
    let desk = Desk::fresh();
    let started = desk.session(ADA);
    let refused = run(desk.factor.enrol(&desk.ports(), started.session(), "a:da"));
    assert_eq!(refused.unwrap_err(), setting(ACCOUNT));
}

#[test]
fn it_is_named_timed_and_kept_as_the_application_says() {
    let mut desk = Desk::fresh();
    desk.sessions = Sessions::new().prefix("notes");
    desk.factor = SecondFactor::new("Notes", key(7), desk.sessions.clone())
        .unwrap()
        .cookie("__Host-notes")
        .unwrap()
        .lasts(Duration::from_mins(1))
        .prefix("notes");
    desk.enrol(ADA);
    desk.held.later(30);
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    let SignInStep::Half(half) = step else {
        panic!("the account has a second factor");
    };
    let cookie = written(half.cookie());
    assert!(cookie.starts_with("__Host-notes="), "{cookie}");
    assert!(cookie.contains("; Max-Age=60;"), "{cookie}");
    let started = desk.session(ADA);
    run(desk.factor.enrol(&desk.ports(), started.session(), "ada")).unwrap();
    assert!(desk.answer(&carrying(half.cookie()), &typed("no")).is_err());
    let mut kinds: Vec<String> = keys(&desk.held, &["notes"])
        .into_iter()
        .map(|key| key[1].clone())
        .collect();
    kinds.sort();
    kinds.dedup();
    let expected = [
        "half-sign-in",
        "limit",
        "second-factor",
        "second-factor-enrolment",
        "session",
    ];
    assert_eq!(kinds, expected);
}

#[test]
fn nothing_is_made_where_nothing_can_be_drawn_or_sealed() {
    let desk = Desk::fresh();
    let started = desk.session(ADA);
    let (kv, clock) = (&*desk.held.kv, &desk.held.clock);
    let dry = FakeRandom::of(Vec::new());
    let ports = FactorPorts {
        sealer: &desk.sealer,
        kv,
        random: &dry,
        clock,
    };
    let undrawn = run(desk.factor.enrol(&ports, started.session(), "ada"));
    assert_eq!(undrawn.unwrap_err(), SignInRefusal::Unrandom);
    let ports = FactorPorts {
        sealer: &RustCrypto::new(FakeRandom::of(Vec::new())),
        kv,
        random: &desk.held.random,
        clock,
    };
    let unsealed = run(desk.factor.enrol(&ports, started.session(), "ada"));
    assert_eq!(unsealed.unwrap_err(), SignInRefusal::Unrandom);
    assert_eq!(
        keys(&desk.held, &["auth", "second-factor-enrolment"]),
        Vec::<Vec<String>>::new()
    );
}

#[test]
fn a_store_that_does_not_answer_signs_nobody_in() {
    let (desk, totp, _) = Desk::enrolled();
    let browser = desk.half();
    let down = || desk.held.kv.fail_next(StoreError::unavailable("down"));
    down();
    assert_eq!(desk.begin(&HeaderMap::new(), ADA).unwrap_err(), DOWN);
    down();
    let refused = desk.answer(&browser, &desk.code(&totp, 0)).unwrap_err();
    assert_eq!(refused, DOWN);
    down();
    assert_eq!(run(desk.factor.of(&*desk.held.kv, ADA)), Err(DOWN));
}

#[test]
fn nothing_shows_a_secret_a_code_or_a_key() {
    let (desk, totp, codes) = Desk::enrolled();
    let started = desk.session(ADA);
    let enrolling = run(desk.factor.enrol(&desk.ports(), started.session(), "ada")).unwrap();
    let secret = enrolling.secret().expose().clone();
    assert!(!format!("{enrolling:?}").contains(&secret));
    let app = Totp::from_base32(&secret).unwrap();
    let enrolled = run(desk
        .factor
        .confirm(&desk.ports(), started.session(), &desk.code(&app, 0)))
    .unwrap();
    let shown = format!("{enrolled:?}");
    for code in enrolled.codes().codes() {
        assert!(!shown.contains(code.expose().as_str()), "{shown}");
    }
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    assert_eq!(format!("{step:?}"), "Half(HalfSignedIn { .. })");
    assert_eq!(
        format!("{:?}", desk.factor),
        "SecondFactor { issuer: \"Notes\", .. }"
    );
    assert_eq!(format!("{:?}", desk.ports()), "FactorPorts { .. }");
    let wrong = desk.answer(&desk.half(), &desk.code(&totp, 0)).unwrap_err();
    assert!(!format!("{wrong:?} {wrong}").contains(&codes[0]));
}
