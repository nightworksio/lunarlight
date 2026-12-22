//! `Lunarlight\Http\Refusal`: the kind of refusal a service's answer is,
//! by its status and headers alone, as `Response::refusal()` reads it.
//!
//! A client of a service falls back on it where the service's own words
//! name no kind it knows. Its one method, `passes()`, says whether a wait
//! may cure it, so it is registered with that method by hand.

use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use super::refusal::{Kind as _, kinds};
use crate::cases;

kinds!(
    /// The kind of refusal a service's answer is, by its status and
    /// headers alone.
    ServiceRefusal = "Lunarlight\\Http\\Refusal", default Rejected, into lunarlight_http::Refusal, [
        /// `401`, or a `403` that asks for no wait and leaves requests.
        Unauthorized = "Unauthorized": "unauthorized",
        /// `402`: the account has spent what it may.
        Quota = "Quota": "quota",
        /// `429`, or a `403` that asks for a wait or says no request is
        /// left.
        RateLimited = "RateLimited": "rate_limited",
        /// `503`: the service cannot answer now.
        Overloaded = "Overloaded": "overloaded",
        /// `413`: the request is larger than the service takes.
        TooLarge = "TooLarge": "too_large",
        /// `404` or `410`: what the request names is not there.
        Gone = "Gone": "gone",
        /// `408`, or a status from `500` on but `501` and `503`.
        ServerError = "ServerError": "server_error",
        /// Any other status that is no success.
        Rejected = "Rejected": "rejected",
    ]
);

impl ServiceRefusal {
    /// The case of the crate's `refusal`, by the name every language gives
    /// it, or none for a kind PHP has no case for yet.
    pub(crate) fn of_crate(refusal: lunarlight_http::Refusal) -> Option<Self> {
        Self::of(refusal.name())
    }
}

/// Registers `Refusal`, whose cases say whether a wait may cure them.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<ServiceRefusal>(vec![FunctionBuilder::new("passes", passes).returns(
        DataType::Bool,
        false,
        false,
    )])
}

/// `Refusal::passes()`: whether a wait may cure it, a rate limit, a
/// service that cannot answer now, or one that failed on its side.
extern "C" fn passes(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<ServiceRefusal>(call).map(|kind| kind.read().passes());
        cases::answer(answered, said);
    });
}
