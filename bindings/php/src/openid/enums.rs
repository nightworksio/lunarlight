//! `Lunarlight\OpenId\Timing` and `Reason`: backed enums whose values are
//! the names every language gives the times and the reasons of the engine.
//!
//! What a time and a reason say is the engine's own words, asked of the
//! crate: `Timing::says()` and `Reason::message()` hold no copy of them.
//! Each case is the crate's case of the same name.

use ext_php_rs::prelude::*;

use super::refusing::{Reasoned, Timed};

/// Which time of a token is not accepted.
#[php_enum]
#[php(name = "Lunarlight\\OpenId\\Timing")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    #[php(value = "expired")]
    Expired,
    #[php(value = "not_yet")]
    NotYet,
    #[php(value = "issued_ahead")]
    IssuedAhead,
    #[php(value = "backward")]
    Backward,
    #[php(value = "too_long")]
    TooLong,
    #[php(value = "no_expiry")]
    NoExpiry,
    #[php(value = "no_issue")]
    NoIssue,
    #[php(value = "not_whole")]
    NotWhole,
}

/// Why a token is refused. An object PHP makes with no constructor holds
/// the first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\OpenId\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    #[default]
    #[php(value = "malformed")]
    Malformed,
    #[php(value = "wrong_signature")]
    WrongSignature,
    #[php(value = "outside_tolerance")]
    OutsideTolerance,
    #[php(value = "unusable_key")]
    UnusableKey,
    #[php(value = "unknown_key")]
    UnknownKey,
    #[php(value = "algorithm")]
    Algorithm,
    #[php(value = "critical")]
    Critical,
    #[php(value = "unfit_key")]
    UnfitKey,
    #[php(value = "wrong_issuer")]
    WrongIssuer,
    #[php(value = "wrong_audience")]
    WrongAudience,
    #[php(value = "wrong_nonce")]
    WrongNonce,
    #[php(value = "stale_sign_in")]
    StaleSignIn,
    #[php(value = "wrong_claim")]
    WrongClaim,
}

impl Timed for Timing {
    fn words(self) -> String {
        self.engine().to_string()
    }
}

impl Reasoned for Reason {
    type Timing = Timing;
    type Engine = lunarlight_openid::TokenError;

    fn engine(self, what: &str, timing: Option<Timing>) -> Self::Engine {
        told(self, what, timing)
    }
}

/// The refusal of `reason`, about `what` and of the time `timing`, as the
/// crate makes it: the same kind, words and explanation, for a refusal a
/// caller makes itself. A refusal that names what it is about names `what`,
/// and one of a time that names none is of one that expired, as every
/// package makes it.
pub(crate) fn told(
    reason: Reason,
    what: &str,
    timing: Option<Timing>,
) -> lunarlight_openid::TokenError {
    use lunarlight_openid::TokenError as Engine;

    let what = what.to_owned();
    match reason {
        Reason::Malformed => Engine::Malformed { what },
        Reason::WrongSignature => Engine::WrongSignature,
        Reason::OutsideTolerance => Engine::OutsideTolerance {
            timing: timing.map_or(lunarlight_openid::Timing::Expired, Timing::engine),
        },
        Reason::UnusableKey => Engine::UnusableKey,
        Reason::UnknownKey => Engine::UnknownKey,
        Reason::Algorithm => Engine::Algorithm,
        Reason::Critical => Engine::Critical,
        Reason::UnfitKey => Engine::UnfitKey,
        Reason::WrongIssuer => Engine::WrongIssuer,
        Reason::WrongAudience => Engine::WrongAudience,
        Reason::WrongNonce => Engine::WrongNonce,
        Reason::StaleSignIn => Engine::StaleSignIn,
        Reason::WrongClaim => Engine::WrongClaim { what },
    }
}

impl Timing {
    /// The crate's time of the same name.
    pub(crate) const fn engine(self) -> lunarlight_openid::Timing {
        use lunarlight_openid::Timing as Engine;

        match self {
            Self::Expired => Engine::Expired,
            Self::NotYet => Engine::NotYet,
            Self::IssuedAhead => Engine::IssuedAhead,
            Self::Backward => Engine::Backward,
            Self::TooLong => Engine::TooLong,
            Self::NoExpiry => Engine::NoExpiry,
            Self::NoIssue => Engine::NoIssue,
            Self::NotWhole => Engine::NotWhole,
        }
    }
}
