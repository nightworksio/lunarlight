use std::future::ready;
use std::sync::Mutex;

use lunarlight_signin::AccountsError;

use super::*;
use crate::testing::finished;
use crate::{FakeAccounts, a_turn};

/// One way an application's accounts are written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It finds an account by any address, once it holds one.
    FindsAnybody,
    /// It finds nobody by a subject.
    KnowsNoSubject,
    /// It finds an account by its address without its password.
    FindsWithoutThePassword,
    /// It makes no account.
    MakesNone,
    /// It cuts a hash that it adds to 255 bytes.
    CutsTheAdded,
    /// It cuts a hash that it keeps to 255 bytes.
    CutsTheKept,
    /// It makes a second account at an address that is taken.
    AddsTwice,
    /// It refuses a second account at an address, and gives the first its
    /// password.
    AddsOver,
    /// It looks whether an address is free, and makes the account later.
    LooksThenAdds,
    /// It keeps a password whatever the account has.
    KeepsOverAny,
    /// It looks whether the account has the password still, and writes later.
    LooksThenKeeps,
    /// It says that every password was kept.
    SaysKept,
    /// It says that no password was kept.
    SaysNotKept,
    /// It keeps nothing, and says that it did what it was asked.
    KeepsNothing,
    /// It keeps a password over any where none was judged, as a `WHERE` that
    /// asks nothing of a `NULL`.
    NoneIsAny,
    /// It keeps no first password, as a `WHERE` that asks what equals `NULL`.
    NoneIsNone,
    /// It keeps a password for each account that has the hash.
    KeepsForAll,
    /// It verifies no address.
    VerifiesNone,
    /// It verifies the address of every account.
    VerifiesAll,
    /// It takes an address for not verified as it keeps a password.
    ForgetsTheAddress,
}

/// Accounts in memory with one flaw.
struct Flawed(Mutex<Vec<Account>>, Flaw);

impl Flawed {
    fn new(flaw: Flaw) -> Self {
        Self(Mutex::default(), flaw)
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
    }

    fn first(&self, is: impl Fn(&Account) -> bool) -> Option<Account> {
        let accounts = self.0.lock().unwrap();
        accounts.iter().find(|account| is(account)).cloned()
    }

    fn takes(&self, address: &str) -> bool {
        self.first(|account| account.address() == address).is_some()
    }

    /// Each account that `is` one to change, as `changed` makes of it.
    fn change(&self, is: impl Fn(&Account) -> bool, changed: impl Fn(Account) -> Account) {
        for account in self.0.lock().unwrap().iter_mut() {
            if is(account) {
                *account = changed(account.clone());
            }
        }
    }

    /// `hash` as it is written, where `cuts` is the flaw that cuts it.
    fn written(&self, hash: &Secret<String>, cuts: Flaw) -> Secret<String> {
        let most = if self.is(cuts) { 255 } else { MOST_HASH_BYTES };
        Secret::new(hash.expose().chars().take(most).collect::<String>())
    }

    /// Whether `account` has the password that was judged, as this one asks.
    fn judged(&self, account: &Account, was: Option<&Secret<String>>) -> bool {
        match was {
            _ if self.is(Flaw::KeepsOverAny) => true,
            None if self.is(Flaw::NoneIsAny) => true,
            None if self.is(Flaw::NoneIsNone) => false,
            was => account.hash() == was,
        }
    }
}

impl Accounts for Flawed {
    fn find(
        &self,
        address: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        let anybody = self.is(Flaw::FindsAnybody);
        let found = self.first(|account| anybody || account.address() == address);
        let bare = self.is(Flaw::FindsWithoutThePassword);
        ready(Ok(if bare {
            found.map(|found| Account::new(found.subject(), address))
        } else {
            found
        }))
    }

    fn of(
        &self,
        subject: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        let known = !self.is(Flaw::KnowsNoSubject);
        ready(Ok(
            self.first(|account| known && account.subject() == subject)
        ))
    }

    async fn add(
        &self,
        address: &str,
        hash: &Secret<String>,
    ) -> Result<Option<String>, AccountsError> {
        let taken = self.takes(address) && !self.is(Flaw::AddsTwice);
        if self.is(Flaw::LooksThenAdds) {
            a_turn().await;
        }
        if taken && self.is(Flaw::AddsOver) {
            let over = |account: Account| account.password(hash.clone());
            self.change(|account| account.address() == address, over);
        }
        if taken || self.is(Flaw::MakesNone) {
            return Ok(None);
        }
        let hash = self.written(hash, Flaw::CutsTheAdded);
        let mut accounts = self.0.lock().unwrap();
        let subject = format!("u{}", accounts.len());
        accounts.push(Account::new(subject.as_str(), address).password(hash));
        Ok(Some(subject))
    }

    async fn keep(&self, subject: &str, new: NewHash<'_>) -> Result<bool, AccountsError> {
        let own = |account: &Account| account.subject() == subject;
        let has = |account: &Account| self.judged(account, new.was());
        let kept = self.first(|account| own(account) && has(account)).is_some();
        if self.is(Flaw::LooksThenKeeps) {
            a_turn().await;
        }
        if kept && !self.is(Flaw::KeepsNothing) {
            let hash = self.written(new.hash(), Flaw::CutsTheKept);
            let forgets = self.is(Flaw::ForgetsTheAddress);
            let every = self.is(Flaw::KeepsForAll);
            self.change(
                |account| own(account) || (every && has(account)),
                |account| {
                    let verified = account.is_verified() && !forgets;
                    account.password(hash.clone()).verified(verified)
                },
            );
        }
        Ok((kept || self.is(Flaw::SaysKept)) && !self.is(Flaw::SaysNotKept))
    }

    fn verify(&self, subject: &str) -> impl Future<Output = Result<(), AccountsError>> + Send {
        let (all, none) = (self.is(Flaw::VerifiesAll), self.is(Flaw::VerifiesNone));
        self.change(
            |account| !none && (all || account.subject() == subject),
            |account| account.verified(true),
        );
        ready(Ok(()))
    }
}

const FOUND: &str = "an account is found by its address and by its subject";
const HANDED_BACK: &str = "the longest hash is handed back as it was kept";
const ONE_ACCOUNT: &str = "an address has one account";
const ADD_RACE: &str = "of requests for one address at once one makes the account";
const JUDGED: &str = "a password is kept only in place of the one that was judged";
const KEEP_RACE: &str = "of writers that judged one password one wins";
const NONE_JUDGED: &str = "a password is not kept over one where none was judged";
const OWN_PASSWORD: &str = "a password is kept for its own account alone";
const OWN_ADDRESS: &str = "an address is verified for its own account alone";

/// Each flaw but the ones that end every case, and the cases that find it.
const FOUND_BY: [(Flaw, &[&str]); 16] = [
    (Flaw::FindsWithoutThePassword, &[FOUND]),
    (Flaw::CutsTheAdded, &[HANDED_BACK]),
    (Flaw::CutsTheKept, &[HANDED_BACK]),
    (Flaw::AddsTwice, &[ONE_ACCOUNT, ADD_RACE]),
    (Flaw::AddsOver, &[ONE_ACCOUNT]),
    (Flaw::LooksThenAdds, &[ADD_RACE]),
    (Flaw::KeepsOverAny, &[JUDGED, KEEP_RACE, NONE_JUDGED]),
    (Flaw::LooksThenKeeps, &[KEEP_RACE]),
    (Flaw::SaysKept, &[JUDGED, KEEP_RACE, NONE_JUDGED]),
    (
        Flaw::SaysNotKept,
        &[HANDED_BACK, JUDGED, KEEP_RACE, OWN_PASSWORD],
    ),
    (
        Flaw::KeepsNothing,
        &[HANDED_BACK, JUDGED, KEEP_RACE, OWN_ADDRESS],
    ),
    (Flaw::NoneIsAny, &[NONE_JUDGED]),
    (Flaw::KeepsForAll, &[OWN_PASSWORD]),
    (Flaw::VerifiesNone, &[OWN_ADDRESS]),
    (Flaw::VerifiesAll, &[OWN_ADDRESS]),
    (Flaw::ForgetsTheAddress, &[OWN_ADDRESS]),
];

/// The cases that accounts with `flaw` fail, and the whole answer.
fn failed(flaw: Flaw) -> (Vec<String>, String) {
    let failures = finished(accounts_conformance().run(&Flawed::new(flaw))).unwrap_err();
    let cases = failures.cases().map(str::to_owned).collect();
    (cases, failures.to_string())
}

/// An account with no password in `accounts`, held to [`first_password`].
fn first_kept(flaw: Flaw) -> Result<(), Failure> {
    let accounts = Flawed::new(flaw);
    let without = Account::new("ada", "ada@example.test");
    accounts.0.lock().unwrap().push(without);
    finished(first_password(&accounts, "ada"))
}

#[test]
fn accounts_in_memory_pass_and_pass_again_beside_what_a_run_left() {
    let accounts = FakeAccounts::default();
    for runs in 1..=2 {
        assert_eq!(finished(accounts_conformance().run(&accounts)), Ok(()));
        let made = accounts.all();
        assert_eq!(made.len(), 11 * runs);
        let held = |account: &Account| {
            let address = account.address();
            address.starts_with("conformance-") && address.ends_with("@lunarlight.example")
        };
        assert!(made.iter().all(held), "{made:?}");
    }
}

#[test]
fn each_flaw_is_found_by_the_cases_about_it_alone() {
    for (flaw, cases) in FOUND_BY {
        assert_eq!(failed(flaw).0, cases, "{flaw:?}");
    }
}

#[test]
fn accounts_that_find_or_make_nobody_or_everybody_pass_no_case() {
    let (cases, shown) = failed(Flaw::MakesNone);
    // Nobody made an account at once either.
    assert_eq!(cases.len(), 9);
    assert!(
        shown.contains("no account was made at a free address"),
        "{shown}"
    );
    let (cases, shown) = failed(Flaw::FindsAnybody);
    // The first case makes the account that is found by every address after.
    assert_eq!(cases.len(), 8, "{shown}");
    assert!(
        shown.contains("an account was found by every address that was tried"),
        "{shown}"
    );
    let (cases, _) = failed(Flaw::KnowsNoSubject);
    // Which of those that ask at once made the account is no subject's.
    assert_eq!(cases.len(), 8);
}

#[test]
fn a_store_that_does_not_answer_fails_the_case_it_was_asked_in() {
    let accounts = FakeAccounts::default();
    accounts.fail_next();
    let failures = finished(accounts_conformance().run(&accounts)).unwrap_err();
    assert_eq!(failures.cases().collect::<Vec<_>>(), [FOUND]);
    assert!(
        failures
            .to_string()
            .ends_with("the accounts did not answer")
    );
}

#[test]
fn a_first_password_is_kept_once() {
    let accounts = FakeAccounts::default();
    accounts.hold(Account::new("ada", "ada@example.test"));
    assert_eq!(finished(first_password(&accounts, "ada")), Ok(()));
    let none = Failure::new("no account of that subject has no password");
    // It has one by then, and there is nobody else.
    assert_eq!(
        finished(first_password(&accounts, "ada")),
        Err(none.clone())
    );
    assert_eq!(finished(first_password(&accounts, "bo")), Err(none));
}

#[test]
fn a_first_password_that_is_never_kept_or_kept_over_another_is_found() {
    let never = Failure::new("a password was not kept in place of the one that was judged");
    assert_eq!(first_kept(Flaw::NoneIsNone), Err(never));
    let twice = "a password was said to be kept in place of one the account had no longer";
    assert_eq!(first_kept(Flaw::NoneIsAny), Err(Failure::new(twice)));
    let nothing = first_kept(Flaw::KeepsNothing);
    // It says of the second as of the first that it was kept.
    assert_eq!(nothing, Err(Failure::new(twice)));
    // The accounts the port makes have a password, so the suite is passed.
    let suite = accounts_conformance();
    assert_eq!(finished(suite.run(&Flawed::new(Flaw::NoneIsNone))), Ok(()));
}
