//! The accounts of an application, who signs in by an address, and what a
//! person is sent, in memory.

use std::collections::BTreeMap;

use lunarlight_secret::Secret;
use lunarlight_signin::{
    Account, Accounts, AccountsError, Addresses, Contact, Contacts, NewHash, Notice, Notices,
    NoticesError,
};

use crate::awaited::awaited;
use crate::held::Held;

/// An [`Accounts`] in memory: each account it is asked to add is
/// `account-1`, `account-2` and on, one to an address. It passes
/// [`accounts_conformance`](crate::conformance::accounts_conformance) as an
/// application's own do. It can be told to fail.
#[derive(Debug, Default)]
pub struct FakeAccounts {
    held: Held<Book>,
}

/// The accounts, in the order they were made.
#[derive(Default)]
struct Book {
    accounts: Vec<Account>,
    fails: bool,
}

impl Book {
    /// It, unless it was told to fail this once.
    fn answering(&mut self) -> Result<&mut Vec<Account>, AccountsError> {
        if std::mem::take(&mut self.fails) {
            return Err(AccountsError);
        }
        Ok(&mut self.accounts)
    }

    /// The account of `subject` replaced by what `changed` makes of it,
    /// where it makes something: whether it did. An account that is not there
    /// is none to change.
    fn change(
        &mut self,
        subject: &str,
        changed: impl FnOnce(&Account) -> Option<Account>,
    ) -> Result<bool, AccountsError> {
        let accounts = self.answering()?;
        let found = accounts
            .iter_mut()
            .find(|account| account.subject() == subject);
        let Some(account) = found else {
            return Ok(false);
        };
        let Some(changed) = changed(account) else {
            return Ok(false);
        };
        *account = changed;
        Ok(true)
    }
}

impl FakeAccounts {
    /// `account` kept with the others, as one made before the test began.
    pub fn hold(&self, account: Account) {
        self.held.lock().accounts.push(account);
    }

    /// Fails the next call, with nothing read or written.
    pub fn fail_next(&self) {
        self.held.lock().fails = true;
    }

    /// Every account, in the order they were made.
    #[must_use]
    pub fn all(&self) -> Vec<Account> {
        self.held.lock().accounts.clone()
    }

    fn first(&self, is: impl Fn(&Account) -> bool) -> Result<Option<Account>, AccountsError> {
        let mut held = self.held.lock();
        let accounts = held.answering()?;
        Ok(accounts.iter().find(|account| is(account)).cloned())
    }

    fn add_now(
        &self,
        address: &str,
        hash: &Secret<String>,
    ) -> Result<Option<String>, AccountsError> {
        let mut held = self.held.lock();
        let accounts = held.answering()?;
        if accounts.iter().any(|one| one.address() == address) {
            return Ok(None);
        }
        let subject = format!("account-{}", accounts.len().saturating_add(1));
        accounts.push(Account::new(subject.as_str(), address).password(hash.clone()));
        Ok(Some(subject))
    }
}

impl Accounts for FakeAccounts {
    async fn find(&self, address: &str) -> Result<Option<Account>, AccountsError> {
        awaited(|| self.first(|account| account.address() == address)).await
    }

    async fn of(&self, subject: &str) -> Result<Option<Account>, AccountsError> {
        awaited(|| self.first(|account| account.subject() == subject)).await
    }

    async fn add(
        &self,
        address: &str,
        hash: &Secret<String>,
    ) -> Result<Option<String>, AccountsError> {
        awaited(|| self.add_now(address, hash)).await
    }

    async fn keep(&self, subject: &str, new: NewHash<'_>) -> Result<bool, AccountsError> {
        let kept = |account: &Account| {
            let judged = account.hash() == new.was();
            judged.then(|| account.clone().password(new.hash().clone()))
        };
        awaited(|| self.held.lock().change(subject, kept)).await
    }

    async fn verify(&self, subject: &str) -> Result<(), AccountsError> {
        let verified = |account: &Account| Some(account.clone().verified(true));
        let changed = awaited(|| self.held.lock().change(subject, verified)).await;
        changed.map(|_| ())
    }
}

/// An [`Addresses`] of the addresses a test names, each signing in as the
/// subject beside it, and nobody by any other. It can be told to fail.
#[derive(Debug, Default)]
pub struct FakeAddresses {
    held: Held<Known<String>>,
}

/// What a test named by a text, each under it.
struct Known<T> {
    named: BTreeMap<String, T>,
    fails: bool,
}

impl<T> Default for Known<T> {
    fn default() -> Self {
        Self {
            named: BTreeMap::new(),
            fails: false,
        }
    }
}

impl<T: Clone> Known<T> {
    /// What is named by `text`, unless it was told to fail this once.
    fn found(&mut self, text: &str) -> Result<Option<T>, AccountsError> {
        if std::mem::take(&mut self.fails) {
            return Err(AccountsError);
        }
        Ok(self.named.get(text).cloned())
    }
}

impl FakeAddresses {
    /// `subject` signing in by `address` from now on.
    pub fn admit(&self, address: &str, subject: &str) {
        let mut held = self.held.lock();
        held.named.insert(address.to_owned(), subject.to_owned());
    }

    /// Fails the next call.
    pub fn fail_next(&self) {
        self.held.lock().fails = true;
    }
}

impl Addresses for FakeAddresses {
    async fn subject(&self, address: &str) -> Result<Option<String>, AccountsError> {
        awaited(|| self.held.lock().found(address)).await
    }
}

/// A [`Contacts`] of the addresses a test names, by whom each reaches, and
/// of nobody else's. It can be told to fail.
#[derive(Debug, Default)]
pub struct FakeContacts {
    held: Held<Known<Contact>>,
}

impl FakeContacts {
    /// `subject` reached at `contact` from now on, an address or one with the
    /// language of whoever reads there.
    pub fn reach(&self, subject: &str, contact: impl Into<Contact>) {
        let mut held = self.held.lock();
        held.named.insert(subject.to_owned(), contact.into());
    }

    /// Fails the next call.
    pub fn fail_next(&self) {
        self.held.lock().fails = true;
    }
}

impl Contacts for FakeContacts {
    async fn contact(&self, subject: &str) -> Result<Option<Contact>, AccountsError> {
        awaited(|| self.held.lock().found(subject)).await
    }
}

/// A [`Notices`] that sends nothing and keeps every notice it is handed,
/// in their order: a test reads the token a link would carry from what it
/// kept. It can be told to fail, and keeps the notice all the same, as a
/// mail service that is down was handed one.
#[derive(Debug, Default)]
pub struct FakeNotices {
    held: Held<Handed>,
}

#[derive(Default)]
struct Handed {
    notices: Vec<Notice>,
    fails: bool,
}

impl FakeNotices {
    /// Fails the next notice, which is kept.
    pub fn fail_next(&self) {
        self.held.lock().fails = true;
    }

    /// Every notice it was handed, the first first.
    #[must_use]
    pub fn sent(&self) -> Vec<Notice> {
        self.held.lock().notices.clone()
    }

    /// The notice it was handed last, taken from what it holds; none
    /// where it holds none.
    #[must_use]
    pub fn take_last(&self) -> Option<Notice> {
        self.held.lock().notices.pop()
    }

    fn send_now(&self, notice: Notice) -> Result<(), NoticesError> {
        let mut held = self.held.lock();
        held.notices.push(notice);
        if std::mem::take(&mut held.fails) {
            Err(NoticesError)
        } else {
            Ok(())
        }
    }
}

impl Notices for FakeNotices {
    async fn send(&self, notice: Notice) -> Result<(), NoticesError> {
        awaited(|| self.send_now(notice)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::finished;

    /// The hash a test keeps in a password's place.
    fn hash(text: &str) -> Secret<String> {
        Secret::new(text.to_owned())
    }

    /// The notice that `address` signs in already.
    fn taken(address: &str) -> Notice {
        Notice::Taken { to: address.into() }
    }

    #[test]
    fn an_account_is_added_once_by_its_address_and_read_by_both_its_names() {
        let accounts = FakeAccounts::default();
        accounts.hold(Account::new("ada", "ada@example.test"));
        let added = finished(accounts.add("bo@example.test", &hash("one")));
        assert_eq!(added, Ok(Some("account-2".to_owned())));
        let again = finished(accounts.add("bo@example.test", &hash("two")));
        assert_eq!(again, Ok(None));
        let expected = Account::new("account-2", "bo@example.test").password(hash("one"));
        let found = finished(accounts.find("bo@example.test"));
        assert_eq!(found, Ok(Some(expected.clone())));
        assert_eq!(finished(accounts.of("account-2")), Ok(Some(expected)));
        assert_eq!(finished(accounts.of("bo@example.test")), Ok(None));
        assert_eq!(accounts.all().len(), 2);
    }

    #[test]
    fn a_password_and_a_verification_change_the_account_they_name_alone() {
        let accounts = FakeAccounts::default();
        let (ada, bo) = (
            Account::new("ada", "ada@example.test"),
            Account::new("bo", "bo@example.test"),
        );
        accounts.hold(ada.clone());
        accounts.hold(bo.clone());
        let kept = |subject: &str, was: Option<&str>, new| {
            let account = Account::new(subject, "a");
            let was = match was {
                Some(was) => account.password(hash(was)),
                None => account,
            };
            finished(accounts.keep(subject, NewHash::over(&was, &hash(new))))
        };
        assert_eq!(kept("bo", Some("none it has"), "no"), Ok(false));
        assert_eq!(kept("nobody", None, "no"), Ok(false));
        assert_eq!(kept("bo", None, "old"), Ok(true));
        assert_eq!(kept("bo", None, "no"), Ok(false));
        assert_eq!(kept("bo", Some("old"), "new"), Ok(true));
        assert_eq!(finished(accounts.verify("bo")), Ok(()));
        assert_eq!(finished(accounts.verify("nobody")), Ok(()));
        let changed = bo.password(hash("new")).verified(true);
        assert_eq!(accounts.all(), [ada, changed]);
    }

    #[test]
    fn the_accounts_fail_once_and_change_nothing() {
        let accounts = FakeAccounts::default();
        accounts.fail_next();
        assert_eq!(finished(accounts.add("a", &hash("h"))), Err(AccountsError));
        assert_eq!(accounts.all(), Vec::<Account>::new());
        accounts.hold(Account::new("ada", "a"));
        accounts.fail_next();
        assert_eq!(finished(accounts.verify("ada")), Err(AccountsError));
        accounts.fail_next();
        assert_eq!(finished(accounts.find("a")), Err(AccountsError));
        let found = finished(accounts.find("a"));
        assert_eq!(found, Ok(Some(Account::new("ada", "a"))));
    }

    #[test]
    fn whoever_was_admitted_signs_in_by_their_address_and_nobody_else() {
        let addresses = FakeAddresses::default();
        addresses.admit("ada@example.test", "ada");
        addresses.fail_next();
        assert_eq!(
            finished(addresses.subject("ada@example.test")),
            Err(AccountsError)
        );
        assert_eq!(
            finished(addresses.subject("ada@example.test")),
            Ok(Some("ada".to_owned()))
        );
        assert_eq!(finished(addresses.subject("bo@example.test")), Ok(None));
    }

    #[test]
    fn a_person_is_reached_at_the_address_a_test_named_and_nobody_else_is() {
        let contacts = FakeContacts::default();
        contacts.reach("ada", "ada@example.test");
        contacts.fail_next();
        assert_eq!(finished(contacts.contact("ada")), Err(AccountsError));
        let found = Ok(Some(Contact::new("ada@example.test")));
        assert_eq!(finished(contacts.contact("ada")), found);
        assert_eq!(finished(contacts.contact("bo")), Ok(None));
    }

    #[test]
    fn a_notice_is_kept_in_its_order_whether_it_was_sent_or_not() {
        let notices = FakeNotices::default();
        assert_eq!(finished(notices.send(taken("a"))), Ok(()));
        notices.fail_next();
        assert_eq!(finished(notices.send(taken("b"))), Err(NoticesError));
        assert_eq!(finished(notices.send(taken("c"))), Ok(()));
        assert_eq!(notices.sent(), [taken("a"), taken("b"), taken("c")]);
        assert_eq!(notices.take_last(), Some(taken("c")));
        assert_eq!(notices.sent().len(), 2);
        // One that is not awaited was handed nothing.
        drop(notices.send(taken("d")));
        assert_eq!(notices.sent().len(), 2);
    }
}
