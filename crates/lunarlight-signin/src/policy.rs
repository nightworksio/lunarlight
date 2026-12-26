//! Who may do what to which thing: a policy, and what asks it.
//!
//! A session or a bearer token says who a request is from. Whether that
//! one may edit this note is the application's own rule, and it is asked
//! in many handlers. A [`Policy`] is that rule in one place, a plain
//! function of who asks and of what, which a test calls with no request
//! at all. A handler asks it through [`Allowed`], made for who asks, of
//! the thing once it has found it.
//!
//! A rule answers one of three [`Ruling`]s. One denied is `403`. One
//! hidden is `404`, and is answered as a thing that is not there is, so
//! that the answer does not say what exists to somebody who may not know.

use std::fmt;
use std::marker::PhantomData;

use crate::refused::SignInRefusal;

/// What a policy rules of one who asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ruling {
    /// They may.
    Allowed,
    /// They may not, and may know that the thing is there: `403`.
    Denied,
    /// They may not, and may not know whether the thing is there: `404`,
    /// answered as a thing that is not there is.
    Hidden,
}

impl Ruling {
    /// [`Allowed`](Self::Allowed) where `may`, and [`Denied`](Self::Denied)
    /// otherwise.
    #[must_use]
    pub const fn allowed_if(may: bool) -> Self {
        if may { Self::Allowed } else { Self::Denied }
    }

    /// [`Allowed`](Self::Allowed) where `may`, and [`Hidden`](Self::Hidden)
    /// otherwise.
    #[must_use]
    pub const fn visible_if(may: bool) -> Self {
        if may { Self::Allowed } else { Self::Hidden }
    }

    /// The ruling as a handler answers it: nothing where they may, and
    /// the refusal of `ability` where they may not.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Forbidden`] where it is [`Denied`](Self::Denied),
    /// and [`SignInRefusal::NotFound`] where it is [`Hidden`](Self::Hidden).
    pub fn held(self, ability: &'static str) -> Result<(), SignInRefusal> {
        match self {
            Self::Allowed => Ok(()),
            Self::Denied => Err(SignInRefusal::Forbidden { ability }),
            Self::Hidden => Err(SignInRefusal::NotFound {
                hidden: Some(ability),
            }),
        }
    }
}

/// One ability, and the rule of who has it: a type of the application's
/// that names what is done, such as `EditNote`.
///
/// The rule is a function of who asks and of the thing alone, so a test
/// asks it with no application, no request and no store.
pub trait Policy {
    /// Who asks: a [`Session`](crate::Session), a
    /// [`Bearer`](crate::Bearer), or a type of the application's own,
    /// such as an account it looked up.
    type Subject;

    /// What the ability is asked of, such as a note. `()` for an ability
    /// that is asked of nothing, such as making one.
    type Resource: ?Sized;

    /// The ability's name, for the application's log and never for the
    /// answer: `note.edit`.
    const ABILITY: &str;

    /// What is ruled of who asks whatever the thing is, asked before the
    /// thing is found: an administrator may, a suspended account may not.
    /// None, as it is unless the policy says, where it depends on the
    /// thing.
    #[must_use]
    fn first(_subject: &Self::Subject) -> Option<Ruling> {
        None
    }

    /// Whether `subject` may, of `resource`.
    #[must_use]
    fn rules(subject: &Self::Subject, resource: &Self::Resource) -> Ruling;
}

/// The policy `P`, asked for one who asks: a handler makes it before it
/// looks anything up, and asks it of the thing with [`on`](Self::on) or
/// [`found`](Self::found) once the thing is found. One that
/// [`Policy::first`] rules out is refused as it is made.
pub struct Allowed<P: Policy> {
    subject: P::Subject,
    /// Whether [`Policy::first`] allowed it whatever the thing is.
    always: bool,
    policy: PhantomData<fn() -> P>,
}

impl<P: Policy> Allowed<P> {
    /// The policy asked for `subject`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Forbidden`] or [`SignInRefusal::NotFound`] where
    /// [`Policy::first`] rules `subject` out whatever the thing is.
    pub fn of(subject: P::Subject) -> Result<Self, SignInRefusal> {
        let first = P::first(&subject);
        if let Some(ruling) = first {
            ruling.held(P::ABILITY)?;
        }
        Ok(Self {
            subject,
            always: first.is_some(),
            policy: PhantomData,
        })
    }

    /// Whether who asks may, of `resource`.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Forbidden`] where the policy denies it, and
    /// [`SignInRefusal::NotFound`] where it hides the thing.
    pub fn on(&self, resource: &P::Resource) -> Result<(), SignInRefusal> {
        if self.always {
            return Ok(());
        }
        P::rules(&self.subject, resource).held(P::ABILITY)
    }

    /// `resource`, where there is one and who asks may: for what a lookup
    /// answered, so that a thing that is not there and a thing that is
    /// hidden are refused as one.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFound`] where there is none, and otherwise as
    /// [`on`](Self::on) says.
    pub fn found(&self, resource: Option<P::Resource>) -> Result<P::Resource, SignInRefusal>
    where
        P::Resource: Sized,
    {
        let resource = resource.ok_or(SignInRefusal::NotFound { hidden: None })?;
        self.on(&resource)?;
        Ok(resource)
    }

    /// Who asks.
    #[must_use]
    pub const fn subject(&self) -> &P::Subject {
        &self.subject
    }

    /// Who asks, the policy let go.
    #[must_use]
    pub fn into_subject(self) -> P::Subject {
        self.subject
    }
}

/// The ability and who asks, as the subject shows itself.
impl<P: Policy> fmt::Debug for Allowed<P>
where
    P::Subject: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Allowed")
            .field("ability", &P::ABILITY)
            .field("subject", &self.subject)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
