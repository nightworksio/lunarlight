use http::Response;
use http::header::SET_COOKIE;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_store::{FailedKind, StoreError};
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom};
use lunarlight_token::Code;

use super::*;
use crate::account::Unkept;
use crate::contacts::Contact;
use crate::testing::{
    Crowded, NOW, Ports, Reached, Recorded, carrying, headers, keys, loaded, proven, run, written,
};

mod enrolling;
mod kept;
mod told;

/// The account most tests sign in to.
const ADA: &str = "account-7";

/// The address the application knows whoever signs in by.
const MAIL: &str = "ada@example.test";

/// The step the tests start at.
const STEP: u64 = 60_000_000;

/// A store that failed or was too busy, as a refusal.
const DOWN: SignInRefusal = SignInRefusal::Store {
    failed: FailedKind::Unavailable,
};

/// A key of 32 bytes to seal under.
fn key(byte: u8) -> SharedKey {
    SharedKey::new(Secret::new(vec![byte; 32])).unwrap()
}

/// `text` as a person typed it.
fn typed(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// The ports the tests hand a second factor, over the store `K`.
type Handed<'d, K> = FactorPorts<'d, Reached, K, RustCrypto<FakeRandom>, FakeRandom, FakeClock>;

/// An application's second factor, and what it is handed.
struct Desk {
    held: Ports,
    sealer: RustCrypto<FakeRandom>,
    factor: SecondFactor,
    sessions: Sessions,
    contacts: Reached,
    told: Recorded,
}

impl Desk {
    /// One whose accounts have no second factor yet.
    fn fresh() -> Self {
        Self {
            held: Ports::seeded(1),
            sealer: RustCrypto::new(FakeRandom::seeded(2)),
            factor: SecondFactor::new("Notes", key(7), Sessions::new()).unwrap(),
            sessions: Sessions::new(),
            contacts: Reached(Ok(Some(MAIL))),
            told: Recorded::new(),
        }
    }

    /// One where the account [`ADA`] has a second factor, enrolled a step
    /// ago; with its secret and its recovery codes.
    fn enrolled() -> (Self, Totp, Vec<String>) {
        let desk = Self::fresh();
        let (totp, codes) = desk.enrol(ADA);
        desk.held.later(30);
        (desk, totp, codes)
    }

    fn ports(&self) -> Handed<'_, FakeKv> {
        self.over(&*self.held.kv)
    }

    /// The same, over the store `kv`.
    fn over<'d, K>(&'d self, kv: &'d K) -> Handed<'d, K> {
        FactorPorts {
            contacts: &self.contacts,
            outbox: &self.told,
            kv,
            sealer: &self.sealer,
            random: &self.held.random,
            clock: &self.held.clock,
        }
    }

    /// A session of `subject`, signed in to just now.
    fn session(&self, subject: &str) -> Started {
        let (ports, none) = (self.ports(), HeaderMap::new());
        let proven = proven(&self.held, &self.sessions, subject);
        let started =
            self.sessions
                .start_proven(ports.kv, ports.random, ports.clock, &none, &proven);
        run(started).unwrap()
    }

    /// A second factor of `subject` enrolled, its first code the one of
    /// now: its secret, and its recovery codes.
    fn enrol(&self, subject: &str) -> (Totp, Vec<String>) {
        let started = self.session(subject);
        let session = started.session();
        let shown = run(self
            .factor
            .enrol(&self.ports(), session, "ada@example.test"));
        let totp = Totp::from_base32(shown.unwrap().secret().expose()).unwrap();
        let first = self.code(&totp, 0);
        let enrolled = run(self.factor.confirm(&self.ports(), session, &first)).unwrap();
        let codes = enrolled.codes().codes().iter();
        (totp, codes.map(|code| code.expose().clone()).collect())
    }

    /// The code of `totp` the step `later` past now.
    fn code(&self, totp: &Totp, later: u64) -> Secret<String> {
        let now = Totp::step_of(self.held.clock.now()).unwrap();
        let code: Code = totp.code(now.saturating_add(later)).unwrap();
        typed(code.expose())
    }

    fn begin(&self, browser: &HeaderMap, subject: &str) -> Result<SignInStep, SignInRefusal> {
        let proving = run(self.sessions.proving(&*self.held.kv, subject))?;
        run(self.factor.begin(&self.ports(), browser, &proving.held()))
    }

    /// The browser of a half sign-in of [`ADA`]'s begun now.
    fn half(&self) -> HeaderMap {
        match self.begin(&HeaderMap::new(), ADA).unwrap() {
            SignInStep::Half(half) => carrying(half.cookie()),
            SignInStep::SignedIn(_) => HeaderMap::new(),
        }
    }

    fn answer(
        &self,
        browser: &HeaderMap,
        code: &Secret<String>,
    ) -> Result<FactorHeld, SignInRefusal> {
        run(self.factor.answer(&self.ports(), browser, code))
    }

    fn recover(&self, browser: &HeaderMap, code: &str) -> Result<FactorHeld, SignInRefusal> {
        let code = typed(code);
        run(self.factor.recover(&self.ports(), browser, &code))
    }

    fn waiting(&self, browser: &HeaderMap) -> Result<String, SignInRefusal> {
        let (kv, clock) = (&*self.held.kv, &self.held.clock);
        run(self.factor.waiting(kv, clock, browser))
    }

    /// The second factor [`ADA`] has.
    fn kept(&self) -> Option<FactorKept> {
        run(self.factor.of(&*self.held.kv, ADA)).unwrap()
    }

    /// The text of the one record kept as `kind`.
    fn record(&self, kind: &str) -> String {
        let pairs = run(self.held.kv.list(&["auth".to_owned(), kind.to_owned()])).unwrap();
        assert_eq!(pairs.len(), 1, "{kind}");
        String::from_utf8(pairs[0].value.clone()).unwrap()
    }
}

/// How many sessions are kept.
fn sessions_kept(desk: &Desk) -> usize {
    keys(&desk.held, &["auth", "session"]).len()
}

#[test]
fn an_account_with_no_second_factor_is_signed_in_by_its_first() {
    let desk = Desk::fresh();
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    let mut response = Response::new(());
    step.set(&mut response).unwrap();
    let set = response.headers()[SET_COOKIE].to_str().unwrap();
    let browser = headers(&[("cookie", set.split(';').next().unwrap())]);
    let session = loaded(&desk.held, &browser).unwrap().unwrap();
    assert_eq!(session.subject(), ADA);
    assert_eq!(desk.kept(), None);
    assert!(matches!(step, SignInStep::SignedIn(_)));
}

#[test]
fn a_half_sign_in_is_no_session_and_opens_nothing_but_its_step() {
    let (desk, ..) = Desk::enrolled();
    let before = sessions_kept(&desk);
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    let SignInStep::Half(half) = &step else {
        panic!("the account has a second factor: {step:?}");
    };
    let id = half.cookie().value().expose();
    let cookie = written(half.cookie());
    assert_eq!(
        cookie,
        format!("__Host-second-factor={id}; Max-Age=300; Path=/; Secure; HttpOnly; SameSite=Lax")
    );
    let mut response = Response::new(());
    step.set(&mut response).unwrap();
    assert_eq!(response.headers()[SET_COOKIE].to_str().unwrap(), cookie);
    assert_eq!(sessions_kept(&desk), before, "no session is begun");
    let browser = carrying(half.cookie());
    assert_eq!(loaded(&desk.held, &browser), Ok(None));
    // Its token handed over as a session's id names none either.
    let as_session = headers(&[("cookie", format!("__Host-session={id}").as_str())]);
    assert_eq!(
        loaded(&desk.held, &as_session),
        Err(SignInRefusal::NoSession)
    );
    assert_eq!(desk.waiting(&browser).as_deref(), Ok(ADA));
}

#[test]
fn a_code_that_holds_begins_a_session_under_an_id_of_its_own() {
    let (desk, totp, _) = Desk::enrolled();
    let carried = desk.session("somebody-else");
    let step = desk.begin(&carrying(carried.cookie()), ADA).unwrap();
    let SignInStep::Half(half) = step else {
        panic!("the account has a second factor");
    };
    // The browser's session stands until the factor holds.
    let old = carrying(carried.cookie());
    assert!(loaded(&desk.held, &old).unwrap().is_some());
    let both = format!(
        "__Host-session={}; __Host-second-factor={}",
        carried.cookie().value().expose(),
        half.cookie().value().expose()
    );
    let browser = headers(&[("cookie", both.as_str())]);
    let held = desk.answer(&browser, &desk.code(&totp, 0)).unwrap();
    assert_eq!(held.started().session().subject(), ADA);
    assert_eq!(held.recovery_left(), RECOVERY_CODES);
    assert_eq!(loaded(&desk.held, &old), Err(SignInRefusal::NoSession));
    let new = carrying(held.started().cookie());
    assert_eq!(loaded(&desk.held, &new).unwrap().unwrap().subject(), ADA);
    let ids = [half.cookie(), held.started().cookie()].map(|one| one.value().expose().clone());
    assert_ne!(ids[0], ids[1]);
    let mut response = Response::new(());
    held.set(&mut response).unwrap();
    let set: Vec<&str> = response
        .headers()
        .get_all(SET_COOKIE)
        .iter()
        .map(|cookie| cookie.to_str().unwrap())
        .collect();
    assert_eq!(
        set,
        [
            written(held.started().cookie()).as_str(),
            "__Host-second-factor=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Lax",
        ]
    );
    assert_eq!(written(held.cleared()), set[1]);
    // The half sign-in is answered, and answers nothing again.
    assert_eq!(desk.waiting(&browser), Err(SignInRefusal::NoFlow));
    desk.held.later(30);
    let again = desk.answer(&browser, &desk.code(&totp, 0));
    assert_eq!(again.unwrap_err(), SignInRefusal::NoFlow);
}

#[test]
fn a_code_is_taken_once_and_none_of_a_step_before_it_after() {
    let (desk, totp, _) = Desk::enrolled();
    // The code the enrolment took is of the step before, and is spent.
    let first = typed(totp.code(STEP).unwrap().expose());
    let browser = desk.half();
    let refused = desk.answer(&browser, &first).unwrap_err();
    assert_eq!(refused, SignInRefusal::SecondFactor);
    let (now, next) = (desk.code(&totp, 0), desk.code(&totp, 1));
    desk.answer(&browser, &next).unwrap();
    let browser = desk.half();
    for spent in [&next, &now] {
        let refused = desk.answer(&browser, spent).unwrap_err();
        assert_eq!(refused, SignInRefusal::SecondFactor);
    }
    desk.held.later(60);
    assert!(desk.answer(&browser, &desk.code(&totp, 0)).is_ok());
}

#[test]
fn a_wrong_code_leaves_the_half_sign_in_to_be_answered_again() {
    let (desk, totp, codes) = Desk::enrolled();
    let browser = desk.half();
    for wrong in ["", "12345", "not a code", codes[0].as_str()] {
        let refused = desk.answer(&browser, &typed(wrong)).unwrap_err();
        assert_eq!(refused, SignInRefusal::SecondFactor, "{wrong}");
    }
    let refused = desk.recover(&browser, desk.code(&totp, 0).expose());
    assert_eq!(refused.unwrap_err(), SignInRefusal::SecondFactor);
    // As an app shows it, in two groups.
    let code = desk.code(&totp, 0).expose().clone();
    let grouped = typed(&format!("{} {}", &code[..3], &code[3..]));
    assert!(desk.answer(&browser, &grouped).is_ok());
}

#[test]
fn a_half_sign_in_ends_soon() {
    let (desk, totp, _) = Desk::enrolled();
    let browser = desk.half();
    desk.held.later(299);
    assert_eq!(desk.waiting(&browser).as_deref(), Ok(ADA));
    desk.held.later(1);
    let late = desk.answer(&browser, &desk.code(&totp, 0));
    assert_eq!(late.unwrap_err(), SignInRefusal::FlowExpired);
    assert_eq!(desk.waiting(&browser), Err(SignInRefusal::NoFlow));
    assert_eq!(desk.waiting(&HeaderMap::new()), Err(SignInRefusal::NoFlow));
}

#[test]
fn a_half_sign_in_is_ended_with_its_subject_s_sessions() {
    let (desk, totp, _) = Desk::enrolled();
    let before = desk.half();
    desk.held.later(1);
    let same = desk.half();
    run(desk.sessions.end_all(&*desk.held.kv, &desk.held.clock, ADA)).unwrap();
    for browser in [&before, &same] {
        assert_eq!(desk.waiting(browser), Err(SignInRefusal::NoFlow));
        let refused = desk.answer(browser, &desk.code(&totp, 0)).unwrap_err();
        assert_eq!(refused, SignInRefusal::NoFlow);
    }
    // One begun after they were is not, though the second is the same.
    let after = desk.half();
    assert!(desk.answer(&after, &desk.code(&totp, 0)).is_ok());
}

/// Contacts whose person's sessions are all ended as they are asked for: a
/// password reset while a code is judged.
struct Resetting<'d>(&'d Desk);

impl Contacts for Resetting<'_> {
    async fn contact(&self, subject: &str) -> Result<Option<Contact>, Unkept> {
        let Desk { held, sessions, .. } = self.0;
        let ended = sessions.end_all(&*held.kv, &held.clock, subject).await;
        ended.map(|()| None).map_err(|_| Unkept)
    }
}

#[test]
fn a_session_whose_password_was_reset_while_its_code_was_judged_is_ended() {
    let (desk, _, codes) = Desk::enrolled();
    let ports = FactorPorts {
        contacts: &Resetting(&desk),
        outbox: &desk.told,
        kv: &*desk.held.kv,
        sealer: &desk.sealer,
        random: &desk.held.random,
        clock: &desk.held.clock,
    };
    let (browser, code) = (desk.half(), typed(&codes[0]));
    let held = run(desk.factor.recover(&ports, &browser, &code)).unwrap();
    let found = loaded(&desk.held, &carrying(held.started().cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn tries_are_counted_by_account_and_recovery_codes_apart() {
    let (desk, totp, codes) = Desk::enrolled();
    // Each from a browser of its own.
    for _ in 0..5 {
        let refused = desk.answer(&desk.half(), &typed("no")).unwrap_err();
        assert_eq!(refused, SignInRefusal::SecondFactor);
    }
    let browser = desk.half();
    let throttled = SignInRefusal::Throttled {
        wait: Some(Duration::from_mins(5)),
    };
    let right = desk.answer(&browser, &desk.code(&totp, 0));
    assert_eq!(right.unwrap_err(), throttled);
    let held = desk.recover(&browser, &codes[0]).unwrap();
    assert_eq!(held.recovery_left(), 9);
    for _ in 0..4 {
        let refused = desk.recover(&desk.half(), "no").unwrap_err();
        assert_eq!(refused, SignInRefusal::SecondFactor);
    }
    let refused = desk.recover(&desk.half(), &codes[1]).unwrap_err();
    assert_eq!(refused, throttled);
    // An application that lets fewer try says so.
    let strict = Rate::every(Duration::from_hours(1)).burst(1);
    let (mut desk, ..) = Desk::enrolled();
    desk.factor = desk.factor.guesses(strict);
    let wait = Some(Duration::from_hours(1));
    let browser = desk.half();
    assert!(desk.answer(&browser, &typed("no")).is_err());
    assert_eq!(
        desk.answer(&browser, &typed("no")).unwrap_err(),
        SignInRefusal::Throttled { wait }
    );
    assert!(desk.recover(&browser, "no").is_err());
    assert_eq!(
        desk.recover(&browser, "no").unwrap_err(),
        SignInRefusal::Throttled { wait }
    );
}

#[test]
fn a_hundred_wrong_codes_in_a_row_turn_the_app_off_until_a_recovery_code_holds() {
    let (mut desk, totp, codes) = Desk::enrolled();
    let many = Rate::every(Duration::from_secs(1)).burst(300);
    desk.factor = desk.factor.guesses(many);
    let browser = desk.half();
    for _ in 1..MOST_WRONG {
        assert!(desk.answer(&browser, &typed("no")).is_err());
    }
    // A wrong recovery code is none of the app's.
    assert!(desk.recover(&browser, "no").is_err());
    assert!(!desk.kept().unwrap().app_off());
    let refused = desk.answer(&browser, &typed("no")).unwrap_err();
    assert_eq!(refused, SignInRefusal::SecondFactor);
    assert!(desk.kept().unwrap().app_off());
    let right = desk.answer(&browser, &desk.code(&totp, 0));
    assert_eq!(right.unwrap_err(), SignInRefusal::Throttled { wait: None });
    desk.recover(&browser, &codes[0]).unwrap();
    assert!(!desk.kept().unwrap().app_off());
    assert!(desk.answer(&desk.half(), &desk.code(&totp, 0)).is_ok());
}

#[test]
fn a_code_that_holds_counts_the_wrong_ones_from_none() {
    let (desk, totp, _) = Desk::enrolled();
    let browser = desk.half();
    assert!(desk.answer(&browser, &typed("no")).is_err());
    assert!(desk.answer(&browser, &typed("no")).is_err());
    assert!(desk.record("second-factor").contains(r#""wrong":2"#));
    desk.answer(&browser, &desk.code(&totp, 0)).unwrap();
    assert!(desk.record("second-factor").contains(r#""wrong":0"#));
}

#[test]
fn a_recovery_code_signs_in_once() {
    let (desk, totp, codes) = Desk::enrolled();
    let held = desk.recover(&desk.half(), &codes[3]).unwrap();
    assert_eq!(held.started().session().subject(), ADA);
    assert_eq!(held.recovery_left(), 9);
    assert_eq!(desk.kept().unwrap().recovery_left(), 9);
    let browser = desk.half();
    let again = desk.recover(&browser, &codes[3]).unwrap_err();
    assert_eq!(again, SignInRefusal::SecondFactor);
    assert!(desk.recover(&browser, &codes[4].to_uppercase()).is_ok());
    // The app is the account's second factor still.
    let held = desk.answer(&desk.half(), &desk.code(&totp, 0)).unwrap();
    assert_eq!(held.recovery_left(), 8);
}

#[test]
fn of_requests_that_carry_one_code_one_is_let_in() {
    let (desk, totp, _) = Desk::enrolled();
    let (one, other) = (desk.half(), desk.half());
    let code = desk.code(&totp, 0);
    assert!(desk.answer(&one, &code).is_ok());
    let refused = desk.answer(&other, &code).unwrap_err();
    assert_eq!(refused, SignInRefusal::SecondFactor);
}

#[test]
fn a_factor_another_request_wrote_is_judged_again_a_few_times() {
    for (busy, holds) in [(2, true), (3, false)] {
        let (desk, totp, _) = Desk::enrolled();
        let browser = desk.half();
        let crowded = Crowded::of(&desk.held.kv, "second-factor", busy);
        let ports = desk.over(&crowded);
        let code = desk.code(&totp, 0);
        let answered = run(desk.factor.answer(&ports, &browser, &code));
        assert_eq!(answered.err(), (!holds).then_some(DOWN), "{busy}");
    }
}

#[test]
fn a_half_sign_in_of_an_account_whose_factor_was_turned_off_is_begun_again() {
    let (desk, totp, codes) = Desk::enrolled();
    let browser = desk.half();
    let owner = desk.session(ADA);
    run(desk.factor.turn_off(&desk.ports(), owner.session())).unwrap();
    let refused = desk.answer(&browser, &desk.code(&totp, 0)).unwrap_err();
    assert_eq!(refused, SignInRefusal::NoFlow);
    let refused = desk.recover(&browser, &codes[0]).unwrap_err();
    assert_eq!(refused, SignInRefusal::NoFlow);
    let step = desk.begin(&HeaderMap::new(), ADA).unwrap();
    assert!(matches!(step, SignInStep::SignedIn(_)));
}

#[test]
fn no_other_sign_in_passes_a_second_factor_by() {
    let (desk, ..) = Desk::enrolled();
    let browser = carrying(desk.session("somebody-else").cookie());
    let before = sessions_kept(&desk);
    let start = |sessions: &Sessions, subject: &str| {
        let (kv, clock) = (&*desk.held.kv, &desk.held.clock);
        let proven = proven(&desk.held, sessions, subject);
        run(sessions.start(kv, &desk.held.random, clock, &browser, &proven))
    };
    let refused = start(&desk.sessions, ADA).unwrap_err();
    let what = "sign-in, which asks for no second factor";
    assert_eq!(refused, SignInRefusal::Setting { what });
    assert_eq!(sessions_kept(&desk), before, "and no session is ended");
    assert!(start(&desk.sessions, "account-8").is_ok());
    // Sessions kept elsewhere are of another application.
    assert!(start(&Sessions::new().prefix("other"), ADA).is_ok());
}

#[test]
fn a_sign_in_of_two_factors_elsewhere_is_let_past_where_the_application_says() {
    let (desk, ..) = Desk::enrolled();
    let proven = proven(&desk.held, &desk.sessions, ADA);
    let waive = || run(desk.factor.waive(&desk.ports(), &HeaderMap::new(), &proven)).unwrap();
    let waived = waive();
    assert_eq!(waived.session().subject(), ADA);
    assert!(loaded(&desk.held, &carrying(waived.cookie())).is_ok());
    // Judged elsewhere before the account's sessions were ended, it is ended
    // with them.
    run(desk.sessions.end_all(&*desk.held.kv, &desk.held.clock, ADA)).unwrap();
    let found = loaded(&desk.held, &carrying(waive().cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
}

#[test]
fn a_first_factor_judged_before_a_reset_begins_nothing_that_stands_after_it() {
    let (desk, ..) = Desk::enrolled();
    let (none, bo) = (HeaderMap::new(), "account-8");
    let judged = [ADA, bo].map(|subject| proven(&desk.held, &desk.sessions, subject));
    for subject in [ADA, bo] {
        run(desk
            .sessions
            .end_all(&*desk.held.kv, &desk.held.clock, subject))
        .unwrap();
    }
    let begun = judged.map(|proven| run(desk.factor.begin(&desk.ports(), &none, &proven)));
    let [
        Ok(SignInStep::Half(half)),
        Ok(SignInStep::SignedIn(started)),
    ] = begun
    else {
        panic!("Ada alone has a second factor");
    };
    let waiting = desk.waiting(&carrying(half.cookie()));
    assert_eq!(waiting, Err(SignInRefusal::NoFlow));
    let found = loaded(&desk.held, &carrying(started.cookie()));
    assert_eq!(found, Err(SignInRefusal::NoSession));
}
