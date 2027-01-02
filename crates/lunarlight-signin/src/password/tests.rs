use std::future::{Future, ready};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex};

use lunarlight_rand::Random;
use lunarlight_store::{Current, FailedKind, Pair, Stamped, StoreError, Versionstamp};
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered as polled};

use super::*;
use crate::account::{AccountsError, DynAccounts};
use crate::notice::{DynNotices, Notices, NoticesError};
use crate::testing::{Ports, Recorded, failing_kv, keys, loaded, run};

mod links;
mod signing;

/// Argon2id at the least it is made with, for tests that hash by the
/// hundred.
const CHEAP: Hashing = Hashing::Argon2id {
    memory: 8,
    passes: 1,
    lanes: 1,
};

/// Another way of hashing than [`CHEAP`], as an account kept long ago
/// has.
const OLDER: Hashing = Hashing::Argon2id {
    memory: 16,
    passes: 1,
    lanes: 1,
};

/// The address most tests sign in by.
const ADA: &str = "ada@example.test";

/// The password most tests choose.
const GOOD: &str = "correct horse";

/// Passwords as an application sets them up, hashed cheaply.
fn passwords() -> Passwords {
    Passwords::new().hashing(CHEAP.below_floor())
}

/// `text` as a password.
fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

/// The hash of `password`, made as `hashing` says, as an account keeps
/// it.
fn hashed(hashing: Hashing, password: &str) -> Secret<String> {
    PasswordHash::salted(hashing.below_floor(), &secret(password), &[7; 16])
        .unwrap()
        .written()
}

/// The application's accounts, in memory: each made is `u0`, `u1` and on.
#[derive(Default)]
struct Book {
    accounts: Mutex<Vec<Account>>,
    /// Whether a read fails.
    unread: AtomicBool,
    /// Whether a write fails.
    unwritten: AtomicBool,
    /// Whether a write is made and its answer lost.
    unanswered: AtomicBool,
    /// How many hashes were kept in place of another.
    keeps: AtomicUsize,
}

impl Book {
    /// The accounts, holding `account`.
    fn holding(account: Account) -> Self {
        let book = Self::default();
        book.accounts.lock().unwrap().push(account);
        book
    }

    /// The account of `subject`.
    fn account(&self, subject: &str) -> Account {
        let accounts = self.accounts.lock().unwrap();
        let found = accounts.iter().find(|account| account.subject == subject);
        found.unwrap().clone()
    }

    /// How many accounts there are.
    fn len(&self) -> usize {
        self.accounts.lock().unwrap().len()
    }

    /// The account of `subject`, changed by `change`.
    fn change(&self, subject: &str, change: impl FnOnce(&mut Account)) {
        let mut accounts = self.accounts.lock().unwrap();
        let found = accounts
            .iter_mut()
            .find(|account| account.subject == subject);
        change(found.unwrap());
    }

    /// The account of `subject`, gone.
    fn remove(&self, subject: &str) {
        let mut accounts = self.accounts.lock().unwrap();
        accounts.retain(|account| account.subject != subject);
    }

    /// What `read` answers of the accounts, unless reads fail.
    fn read<T>(&self, read: impl FnOnce(&[Account]) -> T) -> Result<T, AccountsError> {
        if self.unread.load(SeqCst) {
            return Err(AccountsError);
        }
        Ok(read(&self.accounts.lock().unwrap()))
    }

    /// What `write` answers of the accounts, unless writes fail.
    fn write<T>(&self, write: impl FnOnce(&mut Vec<Account>) -> T) -> Result<T, AccountsError> {
        if self.unwritten.load(SeqCst) {
            return Err(AccountsError);
        }
        let written = write(&mut self.accounts.lock().unwrap());
        if self.unanswered.load(SeqCst) {
            return Err(AccountsError);
        }
        Ok(written)
    }
}

impl Accounts for Book {
    fn find(
        &self,
        address: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        ready(self.read(|accounts| {
            let found = accounts.iter().find(|account| account.address == address);
            found.cloned()
        }))
    }

    fn of(
        &self,
        subject: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        ready(self.read(|accounts| {
            let found = accounts.iter().find(|account| account.subject == subject);
            found.cloned()
        }))
    }

    fn add(
        &self,
        address: &str,
        hash: &Secret<String>,
    ) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send {
        ready(self.write(|accounts| {
            if accounts.iter().any(|account| account.address == address) {
                return None;
            }
            let subject = format!("u{}", accounts.len());
            accounts.push(Account::new(subject.clone(), address).password(hash.clone()));
            Some(subject)
        }))
    }

    fn keep(
        &self,
        subject: &str,
        new: NewHash<'_>,
    ) -> impl Future<Output = Result<bool, AccountsError>> + Send {
        ready(self.write(|accounts| {
            let mut accounts = accounts.iter_mut();
            let found = accounts
                .find(|account| account.subject == subject && account.hash.as_ref() == new.was());
            let Some(account) = found else {
                return false;
            };
            account.hash = Some(new.hash().clone());
            self.keeps.fetch_add(1, SeqCst);
            true
        }))
    }

    fn verify(&self, subject: &str) -> impl Future<Output = Result<(), AccountsError>> + Send {
        ready(self.write(|accounts| {
            for account in accounts.iter_mut() {
                if account.subject == subject {
                    account.verified = true;
                }
            }
        }))
    }
}

/// The password a reset sets while another request is judged.
const RESET: &str = "the owner's new one";

/// The accounts of a [`Book`], beside which another request does something
/// at one moment of a password's work.
struct Beside<'t> {
    book: &'t Book,
    /// How many reads by an address there are up to that moment.
    reads: AtomicUsize,
    /// How many hashes kept there are up to it.
    keeps: AtomicUsize,
    happens: &'t (dyn Fn() + Sync),
}

impl<'t> Beside<'t> {
    /// `happens` just after the accounts of `book` were read by an address
    /// `reads` times.
    fn reading(book: &'t Book, reads: usize, happens: &'t (dyn Fn() + Sync)) -> Self {
        let (reads, keeps) = (AtomicUsize::new(reads), AtomicUsize::new(0));
        Self {
            book,
            reads,
            keeps,
            happens,
        }
    }

    /// `happens` just before a hash is kept in `book` the first time.
    fn keeping(book: &'t Book, happens: &'t (dyn Fn() + Sync)) -> Self {
        let keeps = AtomicUsize::new(1);
        Self {
            keeps,
            ..Self::reading(book, 0, happens)
        }
    }

    /// One of what `left` counts done, which it happens beside the last of.
    fn counted(&self, left: &AtomicUsize) {
        if left.fetch_sub(1, SeqCst) == 1 {
            (self.happens)();
        }
    }
}

impl Accounts for Beside<'_> {
    fn find(
        &self,
        address: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        let found = self.book.find(address);
        self.counted(&self.reads);
        found
    }

    fn of(
        &self,
        subject: &str,
    ) -> impl Future<Output = Result<Option<Account>, AccountsError>> + Send {
        self.book.of(subject)
    }

    fn add(
        &self,
        address: &str,
        hash: &Secret<String>,
    ) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send {
        self.book.add(address, hash)
    }

    fn keep(
        &self,
        subject: &str,
        new: NewHash<'_>,
    ) -> impl Future<Output = Result<bool, AccountsError>> + Send {
        self.counted(&self.keeps);
        self.book.keep(subject, new)
    }

    fn verify(&self, subject: &str) -> impl Future<Output = Result<(), AccountsError>> + Send {
        self.book.verify(subject)
    }
}

/// The ports of a password's work over `book` and what `held` holds.
fn ports<'p, A>(
    book: &'p A,
    held: &'p Ports,
) -> PasswordPorts<'p, A, FakeKv, FakeRandom, StoppedClock> {
    PasswordPorts {
        accounts: book,
        kv: &held.kv,
        random: &held.random,
        clock: &held.clock,
    }
}

/// The ports a test starts with, and accounts with none in them.
fn fresh() -> (Book, Ports) {
    (Book::default(), Ports::seeded(1))
}

/// An account asked for by `address` with `password`, and the token of
/// the link it was sent.
fn registered(book: &Book, held: &Ports, address: &str, password: &str) -> String {
    let sender = Recorded::new();
    run(passwords().register(
        &ports(book, held),
        &sender,
        address,
        &secret(password),
        None,
    ))
    .unwrap();
    let sent = sender.last().unwrap();
    sent.token().unwrap().expose().to_owned()
}

/// What signing in by `address` and `password` answers, from a browser
/// that carries nothing.
fn signed_in(
    passwords: &Passwords,
    book: &Book,
    held: &Ports,
    address: &str,
    password: &str,
) -> Result<Started, SignInError> {
    let sessions = Sessions::new();
    let none = HeaderMap::new();
    let ports = ports(book, held);
    run(passwords.sign_in(&ports, &sessions, &none, address, &secret(password), None))
}

/// Whether `random` has no byte left to give.
fn drained(random: &FakeRandom) -> bool {
    random.fill(&mut [0]).is_err()
}

/// A store that reads what the store it wraps holds, and loses every
/// write to another request.
struct Losing<'k>(&'k FakeKv);

impl Current for Losing<'_> {}

impl Kv for Losing<'_> {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send {
        self.0.get(key)
    }

    fn set_if(
        &self,
        _: &[String],
        _: Vec<u8>,
        _: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send {
        ready(Ok(None))
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        self.0.delete_if(key, expected)
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send {
        self.0.list(prefix)
    }
}

/// What the store keeps as the epoch of the sessions of `subject`.
fn epoch(held: &Ports, subject: &str) -> Option<String> {
    let key = vec![
        "auth".to_owned(),
        "session-epoch".to_owned(),
        Hash::of(subject).hex(),
    ];
    let kept = run(held.kv.get(&key)).unwrap()?;
    Some(String::from_utf8(kept.value).unwrap())
}

#[test]
fn a_password_reset_while_another_request_is_judged_is_the_one_that_is_kept() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let started = signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap();
    let (sessions, told) = (Sessions::new(), Recorded::new());
    let kept = || {
        let account = book.account("u0");
        let hash = PasswordHash::read(account.hash.as_ref().unwrap().expose()).unwrap();
        hash.verifies(&secret(RESET))
    };
    let reset = || book.change("u0", |account| account.hash = Some(hashed(CHEAP, RESET)));
    let changing = Beside::keeping(&book, &reset);
    let with = ports(&changing, &held);
    let (passwords, current) = (passwords(), secret(GOOD));
    let theirs = secret("an attacker's own");
    // Whoever knew the old password changes nothing by it any more.
    let changed = passwords.change(
        &with,
        &told,
        &sessions,
        started.session(),
        &current,
        &theirs,
    );
    assert_eq!(run(changed).unwrap_err(), SignInError::Credentials);
    assert!(kept());
    // Nor does a link that was asked for under it.
    book.change("u0", |account| account.hash = Some(hashed(CHEAP, GOOD)));
    let token = links::forgotten(&passwords, &book, &held, ADA).unwrap();
    let resetting = Beside::keeping(&book, &reset);
    let with = ports(&resetting, &held);
    let set = run(passwords.reset(&with, &told, &sessions, &token, &theirs));
    assert_eq!(set, Err(SignInError::NoToken));
    assert!(kept());
    assert_eq!(told.sent(), Vec::<Notice>::new(), "nothing was changed");
    // Nor does the hash a sign-in makes again of the old one.
    book.change("u0", |account| account.hash = Some(hashed(OLDER, GOOD)));
    let (signing_in, none) = (Beside::keeping(&book, &reset), HeaderMap::new());
    let with = ports(&signing_in, &held);
    assert!(run(passwords.sign_in(&with, &sessions, &none, ADA, &current, None)).is_ok());
    assert!(kept());
}

#[test]
fn an_account_asked_for_is_made_unverified_and_sent_the_link_that_verifies_it() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    assert_eq!(
        run(passwords().register(
            &ports(&book, &held),
            &sender,
            "  Ada@Example.TEST ",
            &secret(GOOD),
            None
        )),
        Ok(())
    );
    // The address is kept trimmed and in lower case.
    let account = book.account("u0");
    assert_eq!(account.address(), ADA);
    assert_eq!(account.subject(), "u0");
    assert!(account.has_password());
    assert!(!account.is_verified());
    // What is kept is a hash made as the application says, of the password.
    let kept = PasswordHash::read(account.hash.as_ref().unwrap().expose()).unwrap();
    assert_eq!(kept.hashing(), CHEAP);
    assert!(kept.verifies(&secret(GOOD)));
    let sent = sender.sent();
    assert_eq!(sent.len(), 1);
    let Notice::Verify { to, token, lasts } = &sent[0] else {
        panic!("{:?}", sent[0]);
    };
    assert_eq!((to.address(), *lasts), (ADA, VERIFY_LASTS));
    assert_eq!(
        run(passwords().verify(&ports(&book, &held), token.expose(), &secret(GOOD))),
        Ok("u0".to_owned())
    );
    assert!(book.account("u0").is_verified());
}

#[test]
fn an_address_that_has_an_account_answers_the_same_and_its_holder_is_told() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let sender = Recorded::new();
    assert_eq!(
        run(passwords().register(
            &ports(&book, &held),
            &sender,
            "ADA@example.test",
            &secret("another password"),
            None
        )),
        Ok(())
    );
    // Nothing was made, and the account's password is the one it had.
    assert_eq!(book.len(), 1);
    assert!(signed_in(&passwords(), &book, &held, ADA, GOOD).is_ok());
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, "another password").unwrap_err(),
        SignInError::Credentials
    );
    assert_eq!(sender.sent(), [Notice::Taken { to: ADA.into() }]);
}

#[test]
fn a_password_is_hashed_whether_its_address_has_an_account_or_not() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    // No hash is made with no pass, so the hashing is what refuses, and it
    // refuses an address that is taken as it does a new one.
    let unmade = Passwords::new().hashing(
        Hashing::Argon2id {
            memory: 8,
            passes: 0,
            lanes: 1,
        }
        .below_floor(),
    );
    for address in [ADA, "bo@example.test"] {
        let sender = Recorded::new();
        assert_eq!(
            run(unmade.register(&ports(&book, &held), &sender, address, &secret(GOOD), None)),
            Err(SignInError::Setting {
                what: "password's hashing"
            })
        );
        assert_eq!(sender.sent(), Vec::<Notice>::new());
    }
    assert_eq!(book.len(), 1);
}

#[test]
fn an_address_is_one_to_254_bytes_once_it_is_trimmed() {
    let longest = format!("{}@example.test", "a".repeat(241));
    assert_eq!(longest.len(), 254);
    let longer = format!("a{longest}");
    for (address, taken) in [
        ("", false),
        ("   ", false),
        ("a", true),
        (longest.as_str(), true),
        (longer.as_str(), false),
    ] {
        let (book, held) = fresh();
        let sender = Recorded::new();
        let expected = if taken {
            Ok(())
        } else {
            Err(SignInError::Address)
        };
        assert_eq!(
            run(passwords().register(&ports(&book, &held), &sender, address, &secret(GOOD), None)),
            expected,
            "{}",
            address.len()
        );
        assert_eq!(book.len(), usize::from(taken));
        // An address that is none asks nothing of a reset either.
        assert_eq!(
            run(passwords().forgot(&ports(&book, &held), &sender, address, None)),
            expected,
            "{}",
            address.len()
        );
    }
}

#[test]
fn a_password_is_held_to_its_fewest_characters_and_its_most_bytes() {
    let bounded = passwords().lengths(8, 16);
    let cases = [
        ("1234567", Err(SignInError::PasswordShort)),
        ("12345678", Ok(())),
        // Seven characters of two bytes each are seven, and eight are eight.
        ("ééééééé", Err(SignInError::PasswordShort)),
        ("éééééééé", Ok(())),
        ("1234567890123456", Ok(())),
        ("12345678901234567", Err(SignInError::PasswordLong)),
    ];
    for (password, expected) in cases {
        let (book, held) = fresh();
        let sender = Recorded::new();
        assert_eq!(
            run(bounded.register(&ports(&book, &held), &sender, ADA, &secret(password), None)),
            expected,
            "{password}"
        );
        assert_eq!(book.len(), usize::from(expected.is_ok()), "{password}");
        assert_eq!(sender.sent().len(), book.len());
        // What was refused cost the address none of its mails.
        assert_eq!(keys(&held, &["auth", "limit"]).len(), book.len());
    }
}

#[test]
fn a_password_is_eight_characters_to_1024_bytes_unless_the_application_says() {
    assert_eq!((FEWEST_PASSWORD_CHARS, MOST_PASSWORD_BYTES), (8, 1024));
    assert_eq!(Passwords::default(), Passwords::new());
    for (length, expected) in [
        (7, Err(SignInError::PasswordShort)),
        (8, Ok(())),
        (1024, Ok(())),
        (1025, Err(SignInError::PasswordLong)),
    ] {
        let (book, held) = fresh();
        let sender = Recorded::new();
        let password = secret(&"p".repeat(length));
        assert_eq!(
            run(passwords().register(&ports(&book, &held), &sender, ADA, &password, None)),
            expected,
            "{length}"
        );
    }
}

#[test]
fn a_hash_that_cannot_be_made_is_refused_by_what_stops_it() {
    // bcrypt reads 72 bytes, whatever a password may be here.
    let bcrypt = Passwords::new().hashing(Hashing::Bcrypt { cost: 4 }.below_floor());
    let (book, held) = fresh();
    let sender = Recorded::new();
    assert_eq!(
        run(bcrypt.register(
            &ports(&book, &held),
            &sender,
            ADA,
            &secret(&"p".repeat(72)),
            None
        )),
        Ok(())
    );
    assert_eq!(
        run(bcrypt.register(
            &ports(&book, &held),
            &sender,
            "bo@example.test",
            &secret(&"p".repeat(73)),
            None
        )),
        Err(SignInError::PasswordLong)
    );
    // A cost below the floor is the application's to mend.
    let floored = Passwords::new().hashing(CHEAP);
    assert_eq!(
        run(floored.register(
            &ports(&book, &held),
            &sender,
            "cy@example.test",
            &secret(GOOD),
            None
        )),
        Err(SignInError::Setting {
            what: "password's hashing"
        })
    );
    // No salt, no hash: nothing guessable is made in its place.
    let dry = Ports {
        random: FakeRandom::of(Vec::new()),
        ..Ports::seeded(1)
    };
    assert_eq!(
        run(passwords().register(
            &ports(&book, &dry),
            &sender,
            "di@example.test",
            &secret(GOOD),
            None
        )),
        Err(SignInError::Unrandom)
    );
    assert_eq!(book.len(), 1);
}

#[test]
fn accounts_that_do_not_answer_are_their_own_refusal() {
    let (book, held) = fresh();
    registered(&book, &held, ADA, GOOD);
    let sender = Recorded::new();
    book.unread.store(true, SeqCst);
    assert_eq!(
        signed_in(&passwords(), &book, &held, ADA, GOOD).unwrap_err(),
        SignInError::Accounts
    );
    assert_eq!(
        run(passwords().forgot(&ports(&book, &held), &sender, ADA, None)),
        Err(SignInError::Accounts)
    );
    assert_eq!(
        run(passwords().verification(&ports(&book, &held), &sender, "u0")),
        Err(SignInError::Accounts)
    );
    book.unread.store(false, SeqCst);
    book.unwritten.store(true, SeqCst);
    assert_eq!(
        run(passwords().register(
            &ports(&book, &held),
            &sender,
            "bo@example.test",
            &secret(GOOD),
            None
        )),
        Err(SignInError::Accounts)
    );
    assert_eq!(sender.sent(), Vec::<Notice>::new());
    assert_eq!(AccountsError.to_string(), "the accounts did not answer");
    assert_eq!(AccountsError.kind(), "unkept");
}

#[test]
fn nothing_shows_a_password_a_hash_or_a_token() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    run(passwords().forgot(&ports(&book, &held), &sender, ADA, None)).unwrap();
    let account = book.account("u0");
    let hash = account.hash.as_ref().unwrap().expose().clone();
    let shown = format!("{account:?}");
    assert!(shown.contains("u0") && shown.contains(ADA), "{shown}");
    assert!(!shown.contains(&hash), "{shown}");
    for notice in sender.sent() {
        let token = notice.token().unwrap().expose().to_owned();
        let shown = format!("{notice:?}");
        assert!(shown.contains(ADA), "{shown}");
        assert!(!shown.contains(&token), "{shown}");
    }
    assert_eq!(format!("{:?}", ports(&book, &held)), "PasswordPorts { .. }");
    let shown = format!("{:?}", passwords());
    assert!(shown.starts_with("Passwords { making: "), "{shown}");
}

#[test]
fn a_notice_names_its_address_its_token_and_its_kind() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    run(passwords().forgot(&ports(&book, &held), &sender, ADA, None)).unwrap();
    run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    let sent = sender.sent();
    let kinds: Vec<&str> = sent.iter().map(Notice::kind).collect();
    assert_eq!(kinds, ["verify", "reset", "taken"]);
    assert!(sent.iter().all(|notice| notice.address() == ADA));
    let tokens: Vec<bool> = sent.iter().map(|notice| notice.token().is_some()).collect();
    assert_eq!(tokens, [true, true, false]);
    // The last is taken from what is held, and the rest stay.
    assert_eq!(sender.last().unwrap().kind(), "taken");
    assert_eq!(sender.sent().len(), 2);
    assert_eq!(NoticesError.to_string(), "the notice was not sent");
    assert_eq!(NoticesError.kind(), "unsent");
}

#[test]
fn a_notice_shows_its_kind_its_address_and_its_token_as_a_token_shows_itself() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)).unwrap();
    run(passwords().forgot(&ports(&book, &held), &sender, ADA, None)).unwrap();
    for (notice, kind, lasts) in [
        (sender.sent().remove(0), "verify", VERIFY_LASTS),
        (sender.sent().remove(1), "reset", RESET_LASTS),
    ] {
        let token = notice.token().unwrap();
        assert_eq!(
            format!("{notice:?}"),
            format!(
                "Notice {{ kind: {kind:?}, address: {ADA:?}, token: {token:?}, lasts: {lasts:?} }}"
            )
        );
    }
    let taken = Notice::Taken { to: ADA.into() };
    assert_eq!(
        format!("{taken:?}"),
        "Notice { kind: \"taken\", address: \"ada@example.test\" }"
    );
}

/// What `sender` answers when it is handed `notice`, as a component
/// generic over the port hands it one.
fn handed(sender: &impl Notices, notice: &Notice) -> Result<(), NoticesError> {
    polled(sender.send(notice.clone())).unwrap()
}

#[test]
fn accounts_and_a_sender_handed_over_as_trait_objects_or_owned_are_the_ports() {
    let (book, _) = fresh();
    let accounts: &dyn DynAccounts = &book;
    let hash = hashed(CHEAP, GOOD);
    let added = polled(accounts.add(ADA, &hash)).unwrap();
    assert_eq!(added, Ok(Some("u0".to_owned())));
    assert_eq!(polled(accounts.add_boxed(ADA, &hash)).unwrap(), Ok(None));
    let kept = |was: &Account| {
        let new = NewHash::over(was, &hash);
        assert_eq!(new.hash(), &hash);
        polled(accounts.keep("u0", new)).unwrap()
    };
    assert_eq!(kept(&Account::new("u0", ADA)), Ok(false));
    assert_eq!(kept(&book.account("u0")), Ok(true));
    assert_eq!(polled(accounts.verify("u0")).unwrap(), Ok(()));
    let found = polled(accounts.find(ADA)).unwrap().unwrap().unwrap();
    assert_eq!(polled(accounts.of("u0")).unwrap(), Ok(Some(found.clone())));
    assert_eq!((found.subject(), found.is_verified()), ("u0", true));
    assert_eq!(found.hash(), Some(&hash));
    assert_eq!(book.keeps.load(SeqCst), 1);

    let recorded = Arc::new(Recorded::new());
    let notice = Notice::Taken { to: ADA.into() };
    let erased: &dyn DynNotices = &*recorded;
    assert_eq!(polled(erased.send_boxed(notice.clone())).unwrap(), Ok(()));
    let boxed: Box<dyn DynNotices> = Box::new(Arc::clone(&recorded));
    let shared: &Recorded = &recorded;
    assert_eq!(handed(&erased, &notice), Ok(()));
    assert_eq!(handed(&boxed, &notice), Ok(()));
    assert_eq!(handed(&recorded, &notice), Ok(()));
    assert_eq!(handed(&shared, &notice), Ok(()));
    assert_eq!(recorded.sent(), vec![notice; 5]);
}

#[test]
fn a_sender_that_fails_changes_no_answer_and_was_handed_the_notice() {
    let (book, held) = fresh();
    let sender = Recorded::failing();
    assert_eq!(
        run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)),
        Ok(())
    );
    assert_eq!(
        run(passwords().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)),
        Ok(())
    );
    assert_eq!(
        run(passwords().forgot(&ports(&book, &held), &sender, ADA, None)),
        Ok(())
    );
    let kinds: Vec<&str> = sender.sent().iter().map(Notice::kind).collect();
    assert_eq!(kinds, ["verify", "taken", "reset"]);
    // The port itself says what happened, for a sender that wraps it.
    let notice = Notice::Taken { to: ADA.into() };
    assert_eq!(run(sender.send(notice.clone())), Err(NoticesError));
    assert_eq!(sender.last(), Some(notice.clone()));
    assert_eq!(run(Recorded::new().send(notice)), Ok(()));
    // What it was handed opens what it was made for all the same.
    let reset = sender.last().unwrap();
    let token = reset.token().unwrap().expose();
    assert_eq!(
        run(passwords().reset(
            &ports(&book, &held),
            &Recorded::new(),
            &Sessions::new(),
            token,
            &secret("a new password")
        )),
        Ok(())
    );
}

#[test]
fn a_password_is_hashed_as_argon2id_at_its_named_cost_unless_the_application_says() {
    let (book, held) = fresh();
    let sender = Recorded::new();
    assert_eq!(
        run(Passwords::new().register(&ports(&book, &held), &sender, ADA, &secret(GOOD), None)),
        Ok(())
    );
    let account = book.account("u0");
    let kept = PasswordHash::read(account.hash.as_ref().unwrap().expose()).unwrap();
    assert_eq!(kept.hashing(), Hashing::ARGON2ID);
    assert!(kept.hashing().meets_floor());
}

#[test]
fn an_account_is_built_from_what_the_application_keeps_of_it() {
    let bare = Account::new("p1", "pat@example.test");
    assert_eq!((bare.subject(), bare.address()), ("p1", "pat@example.test"));
    assert!(!bare.has_password() && !bare.is_verified());
    let whole = bare.clone().password(hashed(CHEAP, GOOD)).verified(true);
    assert!(whole.has_password() && whole.is_verified());
    assert!(!whole.clone().verified(false).is_verified());
    assert_ne!(bare, whole);
    // One the application keeps as verified signs in where only those do.
    let book = Book::holding(whole);
    let held = Ports::seeded(1);
    let strict = passwords().verified_only();
    let started = signed_in(&strict, &book, &held, "pat@example.test", GOOD).unwrap();
    assert_eq!(started.session().subject(), "p1");
}
