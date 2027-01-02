//! Bindings: the engines of Lunarlight as one WebAssembly module, for
//! JavaScript hosts such as Cloudflare Workers.
//!
//! Each engine is behind a feature of its own name, so a Worker that only
//! verifies webhooks carries no redactor and no statement reader (SPEC 2.3):
//!
//! - `redact`: a redactor made from rules, its text, value and stream, and
//!   the values learned while the process runs, the gate, the spellings of a
//!   value and the matching by shape beside it;
//! - `openid`: checking an ID token, or a bearer token, against the rules a
//!   caller states, or screening it with no key;
//! - `webhook`: verifying a delivery or a pushed token, and accepting either
//!   once;
//! - `webhook-id-token`: `webhook` and `openid`, checking the token of a
//!   bot's activity and taking an ID token once as a delivery, which a
//!   Worker that verifies vendors' deliveries leaves out;
//! - `webhook-sign`: `webhook`, and signing a delivery as its vendor would,
//!   which a Worker that only verifies leaves out;
//! - `statement`: detecting and reading a bank's export, and its self-check;
//! - `webauthn`: a passkey's registration and authentication, begun and
//!   checked;
//! - `token`: a short signed token minted and read, and one-time codes
//!   minted and held to their kept form;
//! - `session`: a session's id drawn and keyed, its standing against its
//!   limits, and the check that a request came from the application's own
//!   pages;
//! - `auth`: what a sign-in service carries (ADR-0015), `webauthn`, `token`,
//!   `session` and `webhook-sign` together.
//!
//! Every engine is reached through `lunarlight-bridge`, the surface of JSON
//! and bytes that every binding is a layer over, and this crate is the glue
//! between it and wasm-bindgen. What crosses into the module and out of it
//! is JSON and bytes. A credential crosses as its own text, handed beside
//! the request, whose JSON names it by its place, and is held as the
//! bridge's secret handle from there: a JavaScript host holds no handle of
//! the module's, and no credential is written into JSON. A value of the host
//! is never read here, so what a JavaScript value means, such as a `toJSON`
//! or a `Date`, is settled by the TypeScript package that calls in, in one
//! place, the same way with and without this module. An instant crosses as the
//! milliseconds of a `Date`, in JSON as `{ "milliseconds": n }`, and the
//! `time` module reads the numbers that cross on their own. A failure is a
//! JavaScript `Error` whose `kind` is the name the kind has in every
//! language, and whose `detail` names what else it says, as `timing`. Where
//! the bridge asks the host a question, as `once` asks the store, the glue
//! answers the question and is handed the answer in a call of its own, so a
//! call that breaks off is always one that throws.
//!
//! `versions()` names the engines a build carries, each with its version, so
//! a package hands its work only to a module that answers as its own code
//! does, and keeps its own code for any other. A part of an engine that is
//! a feature of its own, as `webhook-sign` is, is named beside it, so the
//! package signs with its own code where the module carries no signer, and
//! checks a bot's token with its own where it carries no `webhook-id-token`.
//!
//! The engines answer the shared vectors through this module, by
//! `vectors.sh`. Off `wasm32-unknown-unknown` the module has no glue, and
//! what is left is `versions()` and `time`, which the suite tests on the host.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod js;

#[cfg(any(feature = "openid", feature = "redact", feature = "webhook"))]
pub mod time;

/// The engines this build carries, by name, each with its version, as JSON:
/// `{ "redact": "0.1.0", … }`.
///
/// They are named from this crate's own features: a build of the whole
/// workspace turns on in the bridge whatever any crate of it asks for, and
/// the module carries no more than its features say.
#[must_use]
pub fn versions() -> String {
    lunarlight_bridge::versions_of(&[
        #[cfg(feature = "openid")]
        "openid",
        #[cfg(feature = "redact")]
        "redact",
        #[cfg(feature = "session")]
        "session",
        #[cfg(feature = "statement")]
        "statement",
        #[cfg(feature = "token")]
        "token",
        #[cfg(feature = "webauthn")]
        "webauthn",
        #[cfg(feature = "webhook")]
        "webhook",
        #[cfg(feature = "webhook-id-token")]
        "webhook-id-token",
        #[cfg(feature = "webhook-sign")]
        "webhook-sign",
    ])
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_engine_is_named_with_the_version_of_the_build() {
        let versions: serde_json::Value = serde_json::from_str(&super::versions()).unwrap();
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            versions,
            serde_json::json!({
                "openid": version,
                "redact": version,
                "session": version,
                "statement": version,
                "token": version,
                "webauthn": version,
                "webhook": version,
                "webhook-id-token": version,
                "webhook-sign": version,
            })
        );
    }
}
