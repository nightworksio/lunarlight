//! Bindings: the engines of Lunarlight as one surface of JSON and bytes,
//! which every binding to another language is a layer over.
//!
//! What a binding can hand across differs by language: wasm-bindgen hands
//! over strings, bytes and numbers, a C ABI pointers and lengths, a WIT
//! world strings and lists. All of them hand over text and bytes, so this
//! surface takes JSON and bytes and answers JSON and bytes. A binding is
//! then glue alone, and each language's package builds its own typed values
//! from what it is answered, in one place. A value of a host is never read
//! here, so what a host's value means is settled by its package, the same
//! way whichever binding it is handed to.
//!
//! # The surface
//!
//! An operation is a function, or a method of an object the surface hands
//! out where the engine has one worth keeping, such as a redactor made once
//! from its rules or a message read once: a binding keeps the object as a
//! handle. Each takes its request as JSON, whose shape its module's doc
//! writes, and bytes where the engine reads bytes, and answers JSON, bytes,
//! a number or another object. Each component is behind a feature of its
//! name, so a binding carries the components it chooses:
//!
//! - `redact`: a redactor made from rules, its text, value and stream, and
//!   the values learned while the process runs, the gate, the spellings of
//!   a value and the matching by shape beside it;
//! - `statement`: detecting and reading a bank's export, and its
//!   self-check.
//!
//! # Failures
//!
//! A failure is a [`Failure`]: its kind, the name the vectors expect and
//! every language shares; its message, which names no secret it was given;
//! and, where an engine's error says more that a package builds its own
//! error from, its detail. [`Failure::json`] writes all three for a host
//! that is handed text alone. The surface has two kinds of its own, and
//! every other kind is an engine's:
//!
//! - `request`: what was handed in is not what the operation reads, and no
//!   engine was asked anything;
//! - `unanswered`: an engine waited for an answer no host is asked for,
//!   which is a fault of the surface and never the caller's.
//!
//! # Versions
//!
//! [`versions`] names the components a build carries, each with its
//! version, as JSON: `{ "redact": "0.1.0" }`. A package hands its work only
//! to a build that carries its component at the package's own version, and
//! answers with its own code otherwise. A part of a component that is a
//! feature of its own is named beside it, so a package does that part with
//! its own code where the build leaves it out.

#![forbid(unsafe_code)]
#![deny(clippy::arithmetic_side_effects)]

mod failure;
#[cfg(feature = "redact")]
pub mod redact;
#[cfg(feature = "statement")]
pub mod statement;

pub use failure::Failure;

/// The version of every component the bridge carries. The components are
/// released in lockstep during 0.x (SPEC 6), each at the workspace's
/// version, which is this crate's too.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The components this build carries, and the parts of them that are
/// features of their own.
const CARRIED: &[&str] = &[
    #[cfg(feature = "redact")]
    "redact",
    #[cfg(feature = "statement")]
    "statement",
];

/// The components this build carries, by name, each with its version, as
/// JSON: `{ "redact": "0.1.0", … }`.
#[must_use]
pub fn versions() -> String {
    versions_of(CARRIED)
}

/// The components `carried` names, each with its version, as JSON. A
/// binding that carries fewer than the bridge it is built over names its
/// own: a build of the whole workspace turns on in the bridge whatever any
/// crate of it asks for.
#[must_use]
pub fn versions_of(carried: &[&str]) -> String {
    let versions: serde_json::Map<String, serde_json::Value> = carried
        .iter()
        .map(|component| ((*component).to_owned(), VERSION.into()))
        .collect();
    failure::written(&versions)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_component_carried_is_named_with_the_version_of_the_build() {
        let versions: serde_json::Value = serde_json::from_str(&super::versions()).unwrap();
        let version = super::VERSION;
        assert_eq!(
            versions,
            serde_json::json!({ "redact": version, "statement": version })
        );
        assert_eq!(
            super::versions_of(&["redact", "webhook"]),
            format!(r#"{{"redact":"{0}","webhook":"{0}"}}"#, super::VERSION)
        );
    }
}
