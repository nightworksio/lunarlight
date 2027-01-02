//! Every handle the library hands over may go to another thread, which the
//! compiler holds here.

/// Holds `T` to `Send`: a handle is used from any thread, so each type the
/// library hands over as one is checked to be sent between threads where
/// it is built, and one that could not be fails the build.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
pub(super) const fn sent<T: Send>() {}

#[cfg(feature = "cassette")]
const _: () = {
    sent::<crate::cassette::LunarlightCassette>();
    sent::<crate::cassette::LunarlightReplay>();
    sent::<crate::cassette::LunarlightRecorder>();
};
#[cfg(feature = "doctor")]
const _: () = sent::<crate::doctor::LunarlightReport>();
#[cfg(feature = "egress")]
const _: () = sent::<crate::egress::LunarlightEgress>();
#[cfg(feature = "locale")]
const _: () = {
    sent::<crate::locale::LunarlightTag>();
    sent::<crate::locale::LunarlightRange>();
    sent::<crate::locale::LunarlightAcceptLanguage>();
};
#[cfg(feature = "messageformat")]
const _: () = {
    sent::<crate::messageformat::LunarlightMessage>();
    sent::<crate::messageformat::LunarlightPluralRules>();
    sent::<crate::messageformat::LunarlightPluralForms>();
};
#[cfg(feature = "openid")]
const _: () = sent::<crate::openid::LunarlightIdToken>();
#[cfg(feature = "redact")]
const _: () = {
    sent::<crate::redact::LunarlightRedactor>();
    sent::<crate::redact::LunarlightStream>();
    sent::<crate::redact::LunarlightAlike>();
    sent::<crate::redact::learned::LunarlightGate>();
    sent::<crate::redact::learned::LunarlightLearned>();
    sent::<crate::redact::learned::LunarlightTold>();
};
#[cfg(feature = "schedule")]
const _: () = sent::<crate::schedule::LunarlightZone>();
#[cfg(feature = "secret")]
const _: () = sent::<crate::secret::LunarlightSecret>();
#[cfg(feature = "trace")]
const _: () = {
    sent::<crate::trace::LunarlightTraceEndpoint>();
    sent::<crate::trace::LunarlightTraceExport>();
    sent::<crate::trace::LunarlightTracer>();
    sent::<crate::trace::LunarlightSpan>();
    sent::<crate::trace::meter::LunarlightMeter>();
    sent::<crate::trace::meter::LunarlightCounter>();
    sent::<crate::trace::meter::LunarlightHistogram>();
    sent::<crate::trace::logger::LunarlightLogger>();
};
#[cfg(feature = "webhook")]
const _: () = sent::<crate::webhook::LunarlightVerified>();
#[cfg(any(
    feature = "cassette",
    feature = "egress",
    feature = "messageformat",
    feature = "webhook"
))]
const _: () = sent::<crate::task::LunarlightTask>();
