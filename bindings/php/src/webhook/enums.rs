//! `Lunarlight\Webhook\Vendor`, `Hash`, `Encoding`, `Proof`, `Timing`,
//! `Reason` and, with `webhook-sign`, `UnsignedReason`: backed enums whose
//! values are the names every language gives the vendors, hashes,
//! encodings, proofs, times and reasons of the engine.
//!
//! What a time, a reason and a reason not to sign say is the engine's own
//! words, asked of the crate: `Timing::says()`, `Reason::message()` and
//! `UnsignedReason::message()` hold no copy of them. Each case is the
//! crate's case of the same name.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_webhook::SeenError;

use super::scheme::{Bounds, Scheme, vendor_named};
use crate::cases;

/// The vendors of the catalogue, each by the name the engine gives it.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Vendor")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vendor {
    #[php(value = "booking_experts")]
    BookingExperts,
    #[php(value = "calendly")]
    Calendly,
    #[php(value = "discord")]
    Discord,
    #[php(value = "forgejo_gitea")]
    ForgejoGitea,
    #[php(value = "github")]
    GitHub,
    #[php(value = "gitlab")]
    GitLab,
    #[php(value = "gitlab_token")]
    GitLabToken,
    #[php(value = "google_ads")]
    GoogleAds,
    #[php(value = "hubspot")]
    HubSpot,
    #[php(value = "leat")]
    Leat,
    #[php(value = "linkedin")]
    LinkedIn,
    #[php(value = "mailchimp")]
    Mailchimp,
    #[php(value = "matrix_appservice")]
    MatrixAppservice,
    #[php(value = "meta")]
    Meta,
    #[php(value = "mollie")]
    Mollie,
    #[php(value = "pipedrive")]
    Pipedrive,
    #[php(value = "plug_and_pay")]
    PlugAndPay,
    #[php(value = "resos")]
    Resos,
    #[php(value = "shopify")]
    Shopify,
    #[php(value = "slack")]
    Slack,
    #[php(value = "standard_webhooks")]
    StandardWebhooks,
    #[php(value = "standard_webhooks_asymmetric")]
    StandardWebhooksAsymmetric,
    #[php(value = "stripe")]
    Stripe,
    #[php(value = "tally")]
    Tally,
    #[php(value = "trengo")]
    Trengo,
    #[php(value = "twilio")]
    Twilio,
    #[php(value = "typeform")]
    Typeform,
    #[php(value = "webinargeek")]
    WebinarGeek,
    #[php(value = "weeztix")]
    Weeztix,
    #[php(value = "woocommerce")]
    WooCommerce,
    #[php(value = "zapier")]
    Zapier,
}

/// The hash an HMAC of a scheme of one's own is made with.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Hash")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hash {
    #[php(value = "sha1")]
    Sha1,
    #[php(value = "sha256")]
    Sha256,
}

/// How a signature or a key is written as text.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Encoding")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    #[php(value = "text")]
    Text,
    #[php(value = "hex")]
    Hex,
    #[php(value = "base64")]
    Base64,
}

/// What a vendor proved of a delivery: that it signed it, or that it knew
/// the token both sides share.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Proof")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    #[php(value = "signed")]
    Signed,
    #[php(value = "presented")]
    Presented,
}

/// Which time of a delivery or a token is not accepted.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Timing")]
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

/// Why a delivery or a token is refused. An object PHP makes with no
/// constructor holds the first, which PHP never makes of a final class of
/// an extension.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\Reason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    #[default]
    #[php(value = "missing")]
    Missing,
    #[php(value = "repeated")]
    Repeated,
    #[php(value = "malformed")]
    Malformed,
    #[php(value = "wrong_signature")]
    WrongSignature,
    #[php(value = "outside_tolerance")]
    OutsideTolerance,
    #[php(value = "replayed")]
    Replayed,
    #[php(value = "unidentified")]
    Unidentified,
    #[php(value = "unkept")]
    Unkept,
    #[php(value = "no_key")]
    NoKey,
    #[php(value = "unusable_key")]
    UnusableKey,
    #[php(value = "unknown_key")]
    UnknownKey,
    #[php(value = "unaddressed")]
    Unaddressed,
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
    #[php(value = "wrong_account")]
    WrongAccount,
    #[php(value = "wrong_nonce")]
    WrongNonce,
    #[php(value = "stale_sign_in")]
    StaleSignIn,
    #[php(value = "wrong_claim")]
    WrongClaim,
}

#[cfg(feature = "webhook-sign")]
/// Why a delivery cannot be signed. An object PHP makes with no constructor
/// holds the first, which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Webhook\\UnsignedReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnsignedReason {
    #[default]
    #[php(value = "presented")]
    Presented,
    #[php(value = "wrong_key")]
    WrongKey,
    #[php(value = "unusable_key")]
    UnusableKey,
    #[php(value = "unaddressed")]
    Unaddressed,
    #[php(value = "no_id")]
    NoId,
    #[php(value = "no_key_id")]
    NoKeyId,
    #[php(value = "time")]
    Time,
    #[php(value = "encoding")]
    Encoding,
    #[php(value = "label")]
    Label,
    #[php(value = "unwritable")]
    Unwritable,
}

/// The enums whose cases have methods, registered when PHP starts the
/// extension.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let vendor_scheme = FunctionBuilder::new("scheme", scheme).returns(
        DataType::object(Scheme::CLASS_NAME),
        false,
        false,
    );
    let timing_says = FunctionBuilder::new("says", says).returns(DataType::String, false, false);
    let [what, timing] = message_parameters();
    let reason_message = FunctionBuilder::new("message", message)
        .arg(what)
        .not_required()
        .arg(timing)
        .returns(DataType::String, false, false);
    let registered = cases::register::<Vendor>(vec![vendor_scheme])
        .and_then(|()| cases::register::<Timing>(vec![timing_says]))
        .and_then(|()| cases::register::<Reason>(vec![reason_message]));
    #[cfg(feature = "webhook-sign")]
    let registered = registered.and_then(|()| {
        let message = FunctionBuilder::new("message", unsigned_message);
        cases::register::<UnsignedReason>(vec![message.returns(DataType::String, false, false)])
    });
    registered
}

/// `Vendor::scheme()`: how the vendor proves a delivery is its own.
extern "C" fn scheme(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let vendor = cases::this::<Vendor>(call);
        let scheme = vendor.and_then(|vendor| vendor_named(vendor.into()));
        cases::answer(
            answered,
            scheme.map(|scheme| Scheme(scheme, Bounds::default())),
        );
    });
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
/// caller makes itself. A refusal that names what it is about names `what`;
/// one of a time that names none is of one that expired, as every package
/// makes it; and what a store said is `what`, withheld by its caller.
pub(crate) fn told(
    reason: Reason,
    what: &str,
    timing: Option<Timing>,
) -> lunarlight_webhook::Refused {
    use lunarlight_webhook::Refused as Engine;

    let what = what.to_owned();
    match reason {
        Reason::Missing => Engine::Missing { what },
        Reason::Repeated => Engine::Repeated { what },
        Reason::Malformed => Engine::Malformed { what },
        Reason::WrongSignature => Engine::WrongSignature,
        Reason::OutsideTolerance => Engine::OutsideTolerance {
            timing: timing.map_or(lunarlight_webhook::Timing::Expired, Timing::engine),
        },
        Reason::Replayed => Engine::Replayed,
        Reason::Unidentified => Engine::Unidentified,
        Reason::Unkept => Engine::Unkept {
            reason: SeenError::new(what),
        },
        Reason::NoKey => Engine::NoKey,
        Reason::UnusableKey => Engine::UnusableKey,
        Reason::UnknownKey => Engine::UnknownKey,
        Reason::Unaddressed => Engine::Unaddressed,
        Reason::Algorithm => Engine::Algorithm,
        Reason::Critical => Engine::Critical,
        Reason::UnfitKey => Engine::UnfitKey,
        Reason::WrongIssuer => Engine::WrongIssuer,
        Reason::WrongAudience => Engine::WrongAudience,
        Reason::WrongAccount => Engine::WrongAccount,
        Reason::WrongNonce => Engine::WrongNonce,
        Reason::StaleSignIn => Engine::StaleSignIn,
        Reason::WrongClaim => Engine::WrongClaim { what },
    }
}

impl Timing {
    /// The crate's time of the same name.
    pub(crate) const fn engine(self) -> lunarlight_webhook::Timing {
        use lunarlight_webhook::Timing as Engine;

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

#[cfg(feature = "webhook-sign")]
/// `UnsignedReason::message()`: what a refusal to sign says, in the
/// engine's words.
extern "C" fn unsigned_message(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<UnsignedReason>(call);
        let said = said.map(|reason| reason.engine().to_string());
        cases::answer(answered, said);
    });
}

#[cfg(feature = "webhook-sign")]
impl UnsignedReason {
    /// The crate's refusal to sign of the same name.
    pub(crate) const fn engine(self) -> lunarlight_webhook::Unsigned {
        use lunarlight_webhook::Unsigned as Engine;

        match self {
            Self::Presented => Engine::Presented,
            Self::WrongKey => Engine::WrongKey,
            Self::UnusableKey => Engine::UnusableKey,
            Self::Unaddressed => Engine::Unaddressed,
            Self::NoId => Engine::NoId,
            Self::NoKeyId => Engine::NoKeyId,
            Self::Time => Engine::Time,
            Self::Encoding => Engine::Encoding,
            Self::Label => Engine::Label,
            Self::Unwritable => Engine::Unwritable,
        }
    }
}
