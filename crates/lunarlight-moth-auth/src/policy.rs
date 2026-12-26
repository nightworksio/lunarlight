//! A policy asked by a handler: who asks is read from the request, and
//! refused in the handler's place where they are nobody.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use http::Extensions;
use lunarlight_moth::{Extract, Incoming, Wiring};
use lunarlight_signin::Policy;

use crate::bearer::Bearer;
use crate::refused::AuthRefusal;
use crate::session::{MaybeSession, Session};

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
/// an argument, and asks it of the thing with [`on`] or [`found`] once the
/// thing is found, as the `Allowed` of `lunarlight-signin` it stands for.
///
/// The policy's subject is a [`Session`], a [`Bearer`] or a
/// [`MaybeSession`] of this crate. A request from nobody is refused as its
/// session or its token is. One that [`Policy::first`] rules out is refused
/// in the handler's place, before anything is looked up.
///
/// [`on`]: lunarlight_signin::Allowed::on
/// [`found`]: lunarlight_signin::Allowed::found
pub struct Allowed<P: Policy>(lunarlight_signin::Allowed<P>);

impl<P: Policy> Allowed<P> {
    /// Who asks, the policy let go.
    #[must_use]
    pub fn into_subject(self) -> P::Subject {
        self.0.into_subject()
    }
}

impl<P: Policy> Deref for Allowed<P> {
    type Target = lunarlight_signin::Allowed<P>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// The ability and who asks, as the subject shows itself.
impl<P: Policy> fmt::Debug for Allowed<P>
where
    P::Subject: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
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
        let subject = <P::Subject as Asker>::asking(incoming.extensions())?;
        Ok(Self(lunarlight_signin::Allowed::of(subject)?))
    }
}

#[cfg(test)]
mod tests;
