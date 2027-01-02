//! Where a person is reached, as the application says, to be told of a
//! change to their account.

use lunarlight_locale::Tag;

use crate::account::{Account, Accounts, AccountsError, unkept};
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::refused::SignInError;

/// Where a person is sent a notice, and the language it is worded in.
///
/// ```
/// use lunarlight_signin::Contact;
///
/// let ada = Contact::new("ada@example.test").reads("nl".parse()?);
/// assert_eq!(ada.address(), "ada@example.test");
/// assert_eq!(ada.language().map(|language| language.as_str()), Some("nl"));
/// assert_eq!(Contact::from("bo@example.test").language(), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub(crate) address: String,
    pub(crate) language: Option<Tag>,
}

impl Contact {
    /// Whoever is reached at `address`, whose language the application does not
    /// know.
    #[must_use]
    pub fn new(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            language: None,
        }
    }

    /// The same, reading `language`, as the application keeps it of them. An
    /// address says nothing of a language, so none is guessed from one.
    #[must_use]
    pub fn reads(mut self, language: Tag) -> Self {
        self.language = Some(language);
        self
    }

    /// The address.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The language, where one is known.
    #[must_use]
    pub const fn language(&self) -> Option<&Tag> {
        self.language.as_ref()
    }
}

/// An address alone.
impl From<String> for Contact {
    fn from(address: String) -> Self {
        Self::new(address)
    }
}

/// An address alone.
impl From<&str> for Contact {
    fn from(address: &str) -> Self {
        Self::new(address)
    }
}

lunarlight_port::port! {
    /// Where a person is reached: the port a second factor and an access key
    /// ask whom to tell of a change through, which the application
    /// implements over wherever it keeps its accounts.
    ///
    /// The address is one the application knew before the request, and never
    /// one the request names: whoever changes an account that is not theirs
    /// would name their own.
    ///
    /// It is asked before anything is changed, so a change whose person
    /// could not be looked up is not made.
    ///
    /// The method returns `impl Future + Send` and is no `async fn`, so that
    /// a host may move the work to another thread.
    pub trait Contacts: Sync {
        /// Where `subject` is reached and the language they read, where the
        /// application keeps one; or none where it knows no address, which is
        /// told nothing.
        ///
        /// # Errors
        ///
        /// [`AccountsError`] where what the application keeps them in did not
        /// answer.
        fn contact(&self, subject: &str) -> impl Future<Output = Result<Option<Contact>, AccountsError>> + Send => contact_boxed;
    }

    /// [`Contacts`] as a trait object: every `Contacts` is one.
    ///
    /// `Contacts` returns a future of a type each implementation names, so
    /// it cannot be a `dyn Contacts`. This is the same port with the future
    /// boxed, for an application that chooses where its accounts are kept as
    /// it starts. A `dyn DynContacts` is a [`Contacts`] again, and so are a
    /// reference to one, a `Box` of one and an `Arc` of one.
    pub trait DynContacts;
}

/// The [`Contacts`] of an application that keeps [`Accounts`]: each person is
/// reached at the address their account signs in by, in the language it keeps.
#[derive(Debug, Clone, Copy)]
pub struct AccountContacts<A>(pub A);

impl<A: Accounts> Contacts for AccountContacts<A> {
    async fn contact(&self, subject: &str) -> Result<Option<Contact>, AccountsError> {
        let account = self.0.of(subject).await?;
        Ok(account.map(Account::contact))
    }
}

/// Where `subject` is reached, as `contacts` say.
///
/// # Errors
///
/// [`SignInError::Accounts`] where they did not answer.
pub(crate) async fn reached<A: Contacts + ?Sized>(
    contacts: &A,
    subject: &str,
) -> Result<Option<Contact>, SignInError> {
    contacts.contact(subject).await.map_err(unkept)
}

/// `notice` put in `outbox` for whoever is `told`, where there is somebody.
pub(crate) fn tell(outbox: &Outbox, told: Option<Contact>, notice: impl FnOnce(Contact) -> Notice) {
    if let Some(to) = told {
        outbox.put(notice(to));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::testing::{Reached, run};

    #[test]
    fn contacts_handed_over_as_a_trait_object_or_owned_are_the_port() {
        /// Where `contacts` say Ada is, as a component generic over the port
        /// asks it.
        fn asked(contacts: &impl Contacts) -> Result<Option<Contact>, AccountsError> {
            run(contacts.contact("account-7"))
        }
        let ada = Arc::new(Reached(Ok(Some("ada@example.test"))));
        let found = Ok(Some(Contact::new("ada@example.test")));
        let erased: &dyn DynContacts = &*ada;
        assert_eq!(run(erased.contact_boxed("account-7")), found);
        let boxed: Box<dyn DynContacts> = Box::new(Arc::clone(&ada));
        assert_eq!(asked(&erased), found);
        assert_eq!(asked(&boxed), found);
        assert_eq!(asked(&ada), found);
        assert_eq!(asked(&Reached(Err(AccountsError))), Err(AccountsError));
    }

    #[test]
    fn a_person_with_an_account_is_reached_in_the_language_it_keeps() {
        let dutch: Tag = "nl".parse().unwrap();
        let account = Account::new("account-7", "ada@example.test");
        assert_eq!(account.language(), None);
        assert_eq!(account.clone().contact(), "ada@example.test".into());
        let account = account.reads(dutch.clone());
        assert_eq!(account.language(), Some(&dutch));
        let expected = Contact::from("ada@example.test".to_owned()).reads(dutch);
        assert_eq!(account.contact(), expected);
    }
}
