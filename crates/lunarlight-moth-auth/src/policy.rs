//! A policy asked by a handler: who asks is read from the request, and
//! refused in the handler's place where they are nobody.

use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

use http::Extensions;
use lunarlight_moth::{Extract, Incoming, Refusal, Wiring};
use lunarlight_signin::Policy;

use crate::bearer::Bearer;
use crate::refused::AuthRefusal;
use crate::session::{MaybeSession, Session};

/// Who a request is from, as its admission left it beside the request: what
/// an [`Allowed`] argument reads its policy's subject by.
pub trait Asker: Sized {
    /// Why a request is from nobody of this kind: an [`AuthRefusal`], or
    /// that of a credential whose refusal says more, such as where an access
    /// token is issued.
    type Refused: Into<Refusal>;

    /// What has to admit them, as the extractor of the same says it.
    fn wiring() -> Wiring;

    /// Who the request whose `extensions` these are is from.
    ///
    /// # Errors
    ///
    /// The refusal of what the request carried, or of its carrying
    /// nothing.
    fn asking(extensions: &Extensions) -> Result<Self, Self::Refused>;
}

impl Asker for Session {
    type Refused = AuthRefusal;

    fn wiring() -> Wiring {
        <Self as Extract<()>>::wiring()
    }

    fn asking(extensions: &Extensions) -> Result<Self, AuthRefusal> {
        Self::admitted(extensions)
    }
}

impl Asker for Bearer {
    type Refused = AuthRefusal;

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
    type Refused = AuthRefusal;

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
/// The policy's subject is a [`Session`], a [`MaybeSession`], a [`Bearer`],
/// an `AccessKey<S>` or an `AccessToken<S>` of this crate, the last two with
/// the scopes the policy asks of whoever it is asked for. A request from
/// nobody is refused as the subject's own argument refuses it. One that
/// [`Policy::first`] rules out is refused in the handler's place, before
/// anything is looked up.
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
    type Refused = Refusal;

    fn wiring() -> Wiring {
        <P::Subject as Asker>::wiring()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let subject =
            <P::Subject as Asker>::asking(incoming.extensions()).map_err(Into::<Refusal>::into)?;
        let allowed = lunarlight_signin::Allowed::of(subject).map_err(AuthRefusal)?;
        Ok(Self(allowed))
    }
}

#[cfg(test)]
mod tests;
