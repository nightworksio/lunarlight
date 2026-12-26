//! Where a person is reached, as the application says, to be told of a
//! change to their account.

use crate::account::{Accounts, Unkept, unkept};
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::refused::SignInRefusal;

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
        /// The address of `subject`, or none where the application knows
        /// none, which is told nothing.
        ///
        /// # Errors
        ///
        /// [`Unkept`] where what the application keeps them in did not
        /// answer.
        fn address(&self, subject: &str) -> impl Future<Output = Result<Option<String>, Unkept>> + Send => address_boxed;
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
/// reached at the address their account signs in by.
#[derive(Debug, Clone, Copy)]
pub struct AccountContacts<A>(pub A);

impl<A: Accounts> Contacts for AccountContacts<A> {
    async fn address(&self, subject: &str) -> Result<Option<String>, Unkept> {
        let account = self.0.of(subject).await?;
        Ok(account.map(|account| account.address))
    }
}

/// Where `subject` is reached, as `contacts` say.
///
/// # Errors
///
/// [`SignInRefusal::Accounts`] where they did not answer.
pub(crate) async fn reached<A: Contacts + ?Sized>(
    contacts: &A,
    subject: &str,
) -> Result<Option<String>, SignInRefusal> {
    contacts.address(subject).await.map_err(unkept)
}

/// `notice` put in `outbox` for the address `told`, where there is one.
pub(crate) fn tell(outbox: &Outbox, told: Option<String>, notice: impl FnOnce(String) -> Notice) {
    if let Some(address) = told {
        outbox.put(notice(address));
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
        fn asked(contacts: &impl Contacts) -> Result<Option<String>, Unkept> {
            run(contacts.address("account-7"))
        }
        let ada = Arc::new(Reached(Ok(Some("ada@example.test"))));
        let found = Ok(Some("ada@example.test".to_owned()));
        let erased: &dyn DynContacts = &*ada;
        assert_eq!(run(erased.address_boxed("account-7")), found);
        let boxed: Box<dyn DynContacts> = Box::new(Arc::clone(&ada));
        assert_eq!(asked(&erased), found);
        assert_eq!(asked(&boxed), found);
        assert_eq!(asked(&ada), found);
        assert_eq!(asked(&Reached(Err(Unkept))), Err(Unkept));
    }
}
