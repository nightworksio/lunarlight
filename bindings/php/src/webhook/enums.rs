//! `Lunarlight\Webhook\Vendor`, `Hash`, `Encoding`, `Proof`, `Timing`,
//! `Reason` and, with `webhook-sign`, `UnsignedReason`: backed enums whose
//! values are the names every language gives the vendors, hashes,
//! encodings, proofs, times and reasons of the engine.
//!
//! What a time, a reason and a reason not to sign say is the engine's own
//! words, asked of the bridge: `Timing::says()`, `Reason::message()` and
//! `UnsignedReason::message()` hold no copy of them.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;
use lunarlight_bridge::Failure;
use lunarlight_bridge::webhook as bridge;
use serde_json::json;

use super::scheme::{Bounds, Made, Scheme};
use crate::{cases, failure};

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
        cases::answer(
            answered,
            vendor.map(|vendor| {
                let made = Made::Vendor(<&str>::from(vendor).to_owned());
                Scheme(made, Bounds::default())
            }),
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
        let said = cases::this::<Timing>(call).and_then(|timing| {
            let kind: &str = timing.into();
            failure::known(kind, bridge::timing(kind))
        });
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
            told(reason, &what, timing).map(|failure| failure.message)
        });
        cases::answer(answered, said);
    });
}

/// The refusal of `reason`, about `what` and of the time `timing`, as the
/// engine tells it.
///
/// # Errors
///
/// An `Error` that names the reason where the bridge knows no such
/// refusal, which no case of the enum is.
pub(crate) fn told(
    reason: Reason,
    what: &str,
    timing: Option<Timing>,
) -> Result<Failure, PhpException> {
    let kind: &str = reason.into();
    let about = json!({ "what": what, "timing": timing.map(<&str>::from) });
    failure::known(kind, bridge::refused(kind, &about.to_string()))
}

#[cfg(feature = "webhook-sign")]
/// `UnsignedReason::message()`: what a refusal to sign says, in the
/// engine's words.
extern "C" fn unsigned_message(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<UnsignedReason>(call).and_then(unsigned_told);
        let said = said.map(|failure| failure.message);
        cases::answer(answered, said);
    });
}

#[cfg(feature = "webhook-sign")]
/// The refusal to sign for `reason`, as the engine tells it.
///
/// # Errors
///
/// An `Error` that names the reason where the bridge knows no such
/// refusal, which no case of the enum is.
pub(crate) fn unsigned_told(reason: UnsignedReason) -> Result<Failure, PhpException> {
    let kind: &str = reason.into();
    failure::known(kind, bridge::refused_to_sign(kind))
}
