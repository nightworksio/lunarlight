//! Sign-in at a provider, as a handler answers it and is called back: the
//! browser sent on, and what it came back with.

use std::convert::Infallible;
use std::ops::Deref;
use std::sync::Arc;

use lunarlight_moth::{Answer, Answered, Extract, Incoming, Wiring};

use crate::refused::AuthRefusal;

/// Where to send the browser to sign in: the `Redirect` of
/// `lunarlight-signin` that `Provider::begin` answered, which a handler
/// answers with as `Redirect::from(begun)`, a `303` to the provider that
/// sets the sign-in's cookie.
///
/// Its `Debug` shows neither the address, which holds the state, nor the
/// cookie's value.
#[derive(Debug)]
pub struct Redirect(lunarlight_signin::Redirect);

impl From<lunarlight_signin::Redirect> for Redirect {
    fn from(begun: lunarlight_signin::Redirect) -> Self {
        Self(begun)
    }
}

impl Answer for Redirect {
    fn answer(self) -> Answered {
        self.0.response().map_err(AuthRefusal).answer()
    }
}

/// What a browser came back from the provider with, read from the request:
/// the `Callback` of `lunarlight-signin`, which `Provider::finish` is
/// handed. Its `Debug` shows none of it.
#[derive(Debug, Clone)]
pub struct Callback(lunarlight_signin::Callback);

impl Deref for Callback {
    type Target = lunarlight_signin::Callback;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C> Extract<C> for Callback {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let (uri, headers) = (incoming.uri(), incoming.headers());
        Ok(Self(lunarlight_signin::Callback::new(uri, headers)))
    }
}

#[cfg(test)]
mod tests;
