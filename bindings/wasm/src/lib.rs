//! Bindings: the engines of Lunarlight as one WebAssembly module, for
//! JavaScript hosts such as Cloudflare Workers.
//!
//! Each engine is behind a feature of its own name, so a Worker that only
//! verifies webhooks carries no redactor and no statement reader (SPEC 2.3):
//!
//! - `redact`: a redactor made from rules, its text, value and stream, and
//!   the values learned while the process runs, the gate, the spellings of a
//!   value and the matching by shape beside it;
//! - `webhook`: verifying a delivery or a pushed token, checking an ID token
//!   against the rules a caller states, and accepting either once;
//! - `webhook-sign`: `webhook`, and signing a delivery as its vendor would,
//!   which a Worker that only verifies leaves out;
//! - `statement`: detecting and reading a bank's export, and its self-check.
//!
//! What crosses into the module and out of it is JSON and bytes. A value of
//! the host is never read here, so what a JavaScript value means, such as a
//! `toJSON` or a `Date`, is settled by the TypeScript package that calls in,
//! in one place, the same way with and without this module. A failure is a
//! JavaScript `Error` whose `kind` is the name the kind has in every language.
//!
//! `versions()` names the engines a build carries, each with its version, so
//! a package hands its work only to a module that answers as its own code
//! does, and keeps its own code for any other. A part of an engine that is
//! a feature of its own, as `webhook-sign` is, is named beside it, so the
//! package signs with its own code where the module carries no signer.
//!
//! The engines answer the shared vectors through this module, by
//! `vectors.sh`. Off `wasm32-unknown-unknown` the module has no glue, and what
//! is left is the translation between JSON and the engines, which the suite
//! tests on the host.

#![forbid(unsafe_code)]

mod failure;
#[cfg(feature = "webhook")]
pub mod id_token;
#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod js;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "statement")]
pub mod statement;
#[cfg(feature = "webhook")]
pub mod webhook;

pub use failure::Failure;

/// The engines this build carries, by name, each with its version, as JSON:
/// `{ "redact": "0.1.0", … }`.
///
/// The components are released in lockstep during 0.x (SPEC 6), each at the
/// workspace's version, which is this crate's too.
#[must_use]
pub fn versions() -> String {
    let carried: &[&str] = &[
        #[cfg(feature = "redact")]
        "redact",
        #[cfg(feature = "statement")]
        "statement",
        #[cfg(feature = "webhook")]
        "webhook",
        #[cfg(feature = "webhook-sign")]
        "webhook-sign",
    ];
    let versions: serde_json::Map<String, serde_json::Value> = carried
        .iter()
        .map(|engine| ((*engine).to_owned(), env!("CARGO_PKG_VERSION").into()))
        .collect();
    failure::written(&versions)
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
                "redact": version,
                "statement": version,
                "webhook": version,
                "webhook-sign": version,
            })
        );
    }
}
