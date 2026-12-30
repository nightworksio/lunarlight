//! `Lunarlight\OpenId\Timing` and `Reason`: backed enums whose values are
//! the names every language gives the times and the reasons of the engine.
//!
//! What a time and a reason say is the engine's own words, asked of the
//! crate: `Timing::says()` and `Reason::message()` hold no copy of them.
//! Each case is the crate's case of the same name.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use crate::cases;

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

/// The enums whose cases have methods, registered when PHP starts the
/// extension.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let timing_says = FunctionBuilder::new("says", says).returns(DataType::String, false, false);
    let [what, timing] = message_parameters();
    let reason_message = FunctionBuilder::new("message", message)
        .arg(what)
        .not_required()
        .arg(timing)
        .returns(DataType::String, false, false);
    cases::register::<Timing>(vec![timing_says])
        .and_then(|()| cases::register::<Reason>(vec![reason_message]))
}

/// `Timing::says()`: what a refusal says of the time, in the engine's
/// words.
extern "C" fn says(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<Timing>(call).map(|timing| timing.engine().to_string());
        cases::answer(answered, said);
    });
}

/// The parameters of `Reason::message()`.
fn message_parameters() -> [Arg<'static>; 2] {
    [
        Arg::new("what", DataType::String),
        Arg::new("timing", DataType::object(Timing::CLASS_NAME))
            .allow_null()
            .default("null"),
    ]
}

/// `Reason::message()`: what a refusal of the reason says, about `what`
/// and of the time `timing`, in the engine's words.
extern "C" fn message(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let [mut what, mut timing] = message_parameters();
        if call
            .parser()
            .arg(&mut what)
            .not_required()
            .arg(&mut timing)
            .parse()
            .is_err()
        {
            return;
        }
        let given = cases::given::<String>(&mut what, "what")
            .and_then(|what| Ok((what, cases::maybe::<Timing>(&mut timing, "timing")?)));
        let said = given.and_then(|(what, timing)| {
            let reason = cases::this::<Reason>(call)?;
            Ok(told(reason, &what, timing).to_string())
        });
        cases::answer(answered, said);
    });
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
) -> lunarlight_openid::Refused {
    use lunarlight_openid::Refused as Engine;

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
