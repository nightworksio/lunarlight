//! The nonce of an answer, which a page's handler takes as an argument.

use std::fmt;
use std::sync::Arc;

use http::StatusCode;
use lunarlight_http::Nonce;

use crate::carried::Carried;
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// The source of random bytes an application is handed, by which one that
/// has it is told from one that has none.
pub(crate) enum Source {}

/// What gives a page its nonce.
pub(crate) fn need() -> Need {
    Need::given::<Source>("the nonce of its answer", "`App::random`")
}

/// The nonce of the answer, drawn for it alone from the host's source of
/// random bytes, which the handler writes on each script and style it puts
/// in its page: the `Content-Security-Policy` of the answer then names it.
///
/// The same nonce is handed to each argument that asks for it. An answer
/// whose handler took one is `Cache-Control: no-store`, whatever the
/// handler says, as a nonce is used once.
///
/// Every host gives the application its source, and one that is served with
/// none, and has a page that takes a nonce, does not start. Where the
/// source fails the request is refused as [`NonceUndrawn`], a `500`: a page
/// with a nonce that can be guessed is held to nothing.
impl<C> Extract<C> for Nonce {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let carried = Carried::of(incoming.parts());
        carried
            .ok_or_else(|| Refusal::Unwired { need: need() })?
            .nonce()
    }
}

/// That the application's source of random bytes gave none for the nonce a
/// page's handler takes: a fault of its host's, answered `500` as a refusal
/// of the kind `nonce`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NonceUndrawn;

impl NonceUndrawn {
    /// Its kind, in `snake_case`: what a caller matches on.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        "nonce"
    }
}

impl fmt::Display for NonceUndrawn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the page needs a nonce, and the source of random bytes could not give one")
    }
}

impl std::error::Error for NonceUndrawn {}

impl From<NonceUndrawn> for Refusal {
    fn from(undrawn: NonceUndrawn) -> Self {
        FeatureRefusal::new(undrawn, undrawn.kind(), StatusCode::INTERNAL_SERVER_ERROR)
            .explained(
                "The page could not be written.",
                "The server could not draw the random number that marks the page's own scripts.",
                "Ask for the page again; if it goes on, the application needs mending.",
            )
            .into()
    }
}

#[cfg(test)]
mod tests;
