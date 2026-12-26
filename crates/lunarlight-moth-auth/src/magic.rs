//! What a browser followed a sign-in link with, as an argument a handler
//! takes.

use std::convert::Infallible;
use std::ops::Deref;
use std::sync::Arc;

use lunarlight_moth::{Extract, Incoming, Wiring};

/// What a browser followed a sign-in link with, read from the request: the
/// `Followed` of `lunarlight-signin`, which `MagicLinks::check` and
/// `MagicLinks::open` are handed.
///
/// It is the token the request's query names. The page that asks first
/// posts the token in a form's field, and that request's is made by the
/// engine's own `Followed::carrying`. Its `Debug` shows neither the token
/// nor the browser's headers.
#[derive(Debug, Clone)]
pub struct Followed(lunarlight_signin::Followed);

impl Deref for Followed {
    type Target = lunarlight_signin::Followed;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C> Extract<C> for Followed {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let (uri, headers) = (incoming.uri(), incoming.headers());
        Ok(Self(lunarlight_signin::Followed::new(uri, headers)))
    }
}

#[cfg(test)]
mod tests;
