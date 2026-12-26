//! Who may do what to which thing: a policy, and the extractor that asks
//! it.
//!
//! A session or a bearer token says who a request is from. Whether that
//! one may edit this note is the application's own rule, and it is asked
//! in many handlers. A [`Policy`] is that rule in one place, a plain
//! function of who asks and of what, which a test calls with no request
//! at all. A handler names the policy it needs as an [`Allowed`]
//! argument, and asks it of the thing once it has found it.
//!
//! A rule answers one of three [`Ruling`]s. One denied is `403`. One
//! hidden is `404`, and is answered as a thing that is not there is, so
//! that the answer does not say what exists to somebody who may not know.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use http::Extensions;
use lunarlight_moth::{Extract, Incoming, Wiring};

use crate::bearer::Bearer;
use crate::refused::AuthRefusal;
use crate::session::{MaybeSession, Session};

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
    /// [`AuthRefusal::Forbidden`] where it is [`Denied`](Self::Denied),
    /// and [`AuthRefusal::NotFound`] where it is [`Hidden`](Self::Hidden).
    pub fn held(self, ability: &'static str) -> Result<(), AuthRefusal> {
        match self {
            Self::Allowed => Ok(()),
            Self::Denied => Err(AuthRefusal::Forbidden { ability }),
            Self::Hidden => Err(AuthRefusal::NotFound {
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
    /// Who asks: a [`Session`], a [`Bearer`] or a [`MaybeSession`], which
    /// an [`Allowed`] argument reads from the request, or a type of the
    /// application's own that a handler makes, such as an account it
    /// looked up.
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

/// Who a request is from, as its admission left it beside the request: what
/// an [`Allowed`] argument reads its policy's subject by.
pub trait Asker: Sized {
    /// What has to admit them, as the extractor of the same says it.
    fn wiring() -> Wiring;

    /// Who the request whose `extensions` these are is from.
    ///
    /// # Errors
    ///
    /// The refusal of what the request carried, or of its carrying
    /// nothing.
    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal>;
}

impl Asker for Session {
    fn wiring() -> Wiring {
        <Self as Extract<()>>::wiring()
    }

    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        Self::admitted(extensions)
    }
}

impl Asker for Bearer {
    fn wiring() -> Wiring {
        <Self as Extract<()>>::wiring()
    }

    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        Self::admitted(extensions)
    }
}

/// Anyone asks, signed in or not: for a policy that lets a guest read
/// what is public.
impl Asker for MaybeSession {
    fn wiring() -> Wiring {
        <Self as Extract<()>>::wiring()
    }

    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        Ok(Self(Session::admitted(extensions).ok()))
    }
}

/// The policy `P`, asked for who a request is from: a handler takes it as
/// an argument, and asks it of the thing with [`on`](Self::on) or
/// [`found`](Self::found) once the thing is found.
///
/// A request from nobody is refused as its session or its token is. One
/// that [`Policy::first`] rules out is refused in the handler's place,
/// before anything is looked up.
pub struct Allowed<P: Policy> {
    subject: P::Subject,
    /// Whether [`Policy::first`] allowed it whatever the thing is.
    always: bool,
    policy: PhantomData<fn() -> P>,
}

impl<P: Policy> Allowed<P> {
    /// The policy asked for `subject`: for a handler whose policy rules
    /// of a subject of the application's own, which it made, and for a
    /// test.
    ///
    /// # Errors
    ///
    /// [`AuthRefusal::Forbidden`] or [`AuthRefusal::NotFound`] where
    /// [`Policy::first`] rules `subject` out whatever the thing is.
    pub fn of(subject: P::Subject) -> Result<Self, AuthRefusal> {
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
    /// [`AuthRefusal::Forbidden`] where the policy denies it, and
    /// [`AuthRefusal::NotFound`] where it hides the thing.
    pub fn on(&self, resource: &P::Resource) -> Result<(), AuthRefusal> {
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
    /// [`AuthRefusal::NotFound`] where there is none, and otherwise as
    /// [`on`](Self::on) says.
    pub fn found(&self, resource: Option<P::Resource>) -> Result<P::Resource, AuthRefusal>
    where
        P::Resource: Sized,
    {
        let resource = resource.ok_or(AuthRefusal::NotFound { hidden: None })?;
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

/// A handler takes the policy it needs as an argument. A request from
/// nobody the policy's subject can be read of, and one the policy rules
/// out whatever the thing is, are answered with the refusal in the
/// handler's place.
impl<C, P> Extract<C> for Allowed<P>
where
    P: Policy,
    P::Subject: Asker,
{
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        <P::Subject as Asker>::wiring()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, AuthRefusal> {
        Self::of(<P::Subject as Asker>::asking(incoming.extensions())?)
    }
}

#[cfg(test)]
mod tests;
