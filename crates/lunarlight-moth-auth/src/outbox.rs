//! The outbox a handler takes: where a sign-in's notices wait until the
//! request was answered.

use std::future::ready;
use std::ops::Deref;
use std::sync::Arc;

use http::request::Parts;
use lunarlight_moth::{Admission, After, Extract, Incoming, Need, Refusal, Then, Wiring};
use lunarlight_port::Boxed;

/// Where what a person is sent waits until the request that asked for it was
/// answered: the `Outbox` of `lunarlight-signin` the application was handed
/// with [`AppAuth::outbox`], which `Passwords` and `MagicLinks` put a notice
/// in.
///
/// A handler takes it as an argument and hands it on. An application that
/// was handed none does not start, so no notice waits where nothing sends
/// it.
///
/// It is a list in memory for a sign-in's notices alone. The `Outbox` of
/// `lunarlight-queue` is a table that keeps an application's own messages
/// with the data they belong to.
///
/// ```
/// use lunarlight_moth::App;
/// use lunarlight_moth_auth::{AppAuth, Outbox};
/// use lunarlight_signin::{Notice, Notices, NoticesError};
///
/// /// What sends the application's mail.
/// struct Mailed;
///
/// impl Notices for Mailed {
///     async fn send(&self, _: Notice) -> Result<(), NoticesError> {
///         Ok(())
///     }
/// }
///
/// async fn forgot(outbox: Outbox) -> &'static str {
///     outbox.put(Notice::Taken { to: "ada@example.test".into() });
///     "Look for our mail."
/// }
///
/// let outbox = lunarlight_signin::Outbox::new(Mailed, |lost| eprintln!("{lost}"));
/// let app = App::new(()).outbox(outbox).post("/forgot", forgot)?;
/// # drop(app);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// [`AppAuth::outbox`]: crate::AppAuth::outbox
#[derive(Debug, Clone)]
pub struct Outbox(lunarlight_signin::Outbox);

impl Outbox {
    /// What a route that takes one asks of its application.
    fn need() -> Need {
        Need::admission::<Posting>("an outbox", "`AppAuth::outbox`")
    }
}

impl Deref for Outbox {
    type Target = lunarlight_signin::Outbox;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C> Extract<C> for Outbox {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        incoming.given(Self::need)
    }
}

/// What puts the application's outbox beside each request, and sends what it
/// holds once the request was answered.
pub(crate) struct Posting(pub(crate) lunarlight_signin::Outbox);

impl Admission for Posting {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        request.extensions.insert(Outbox(self.0.clone()));
        ready(())
    }
}

impl After for Posting {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        if then == Then::Runs {
            self.0.begin()
        } else {
            self.0.finish()
        }
    }
}

#[cfg(test)]
mod tests;
