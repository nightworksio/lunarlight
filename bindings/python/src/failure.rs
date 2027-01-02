//! What Python is told where the bridge does not answer: one exception,
//! `Failure`, whose arguments are the bridge's failure as JSON and what its
//! engine's error said, as JSON too, or `None`, which its `said` reads.
//!
//! The exception is in every build, since the module names it whatever it
//! carries; what raises it is in the builds of a component, which call it.

pyo3::create_exception!(
    lunarlight_native,
    Failure,
    pyo3::exceptions::PyException,
    "Why an engine did not answer: two arguments, the failure as JSON, { \"kind\", \"message\", \"detail\" }, which the package of the component reads into an error of its own, and what the engine's error said in no language as JSON, { \"id\", \"arguments\" } with each private argument null, or None where it is said in words alone, which said reads."
);

/// What a call of the extension comes to: its answer, or what Python is
/// raised. It is named `Result`, as PyO3's own alias is not, since
/// cargo-mutants knows a result by that name alone: behind another it makes
/// replacements that never compile, and none that answer something else.
pub(crate) type Result<T, E = pyo3::PyErr> = std::result::Result<T, E>;

mod said;
pub(crate) use said::told;

#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "session",
    feature = "statement",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) use raising::guarded;

#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "locale",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "secret",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) use raising::answered;

#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "hls",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
pub(crate) use raising::guarded_over;

#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "openid",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "session",
    feature = "statement",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
mod raising;
