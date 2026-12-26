//! The version each component is registered with, as
//! `LUNARLIGHT_<COMPONENT>_VERSION`.
//!
//! Each component has a version of its own, and not the extension's, so
//! that a caller can ask whether a component is there and at which
//! version.

use ext_php_rs::constant::IntoConst;

/// The components this build carries, by the name in their constant.
const COMPONENTS: &[&str] = &[
    #[cfg(feature = "backoff")]
    "BACKOFF",
    #[cfg(feature = "cbor")]
    "CBOR",
    #[cfg(feature = "clock")]
    "CLOCK",
    #[cfg(feature = "codegen")]
    "CODEGEN",
    #[cfg(feature = "crawl")]
    "CRAWL",
    #[cfg(feature = "crypto")]
    "CRYPTO",
    #[cfg(feature = "crypto-rustcrypto")]
    "CRYPTO_RUSTCRYPTO",
    #[cfg(feature = "csv")]
    "CSV",
    #[cfg(feature = "egress")]
    "EGRESS",
    #[cfg(feature = "egress-tokio")]
    "EGRESS_TOKIO",
    #[cfg(feature = "glob")]
    "GLOB",
    #[cfg(feature = "http")]
    "HTTP",
    #[cfg(feature = "ident")]
    "IDENT",
    #[cfg(feature = "ip")]
    "IP",
    #[cfg(feature = "json")]
    "JSON",
    #[cfg(feature = "jsonld")]
    "JSONLD",
    #[cfg(feature = "named")]
    "NAMED",
    #[cfg(feature = "locale")]
    "LOCALE",
    #[cfg(feature = "merge")]
    "MERGE",
    #[cfg(feature = "messageformat")]
    "MESSAGEFORMAT",
    #[cfg(feature = "problem")]
    "PROBLEM",
    #[cfg(feature = "redact")]
    "REDACT",
    #[cfg(feature = "schedule")]
    "SCHEDULE",
    #[cfg(feature = "secret")]
    "SECRET",
    #[cfg(feature = "shown")]
    "SHOWN",
    #[cfg(feature = "socket")]
    "SOCKET",
    #[cfg(feature = "sse")]
    "SSE",
    #[cfg(feature = "statement")]
    "STATEMENT",
    #[cfg(feature = "trace")]
    "TRACE",
    #[cfg(feature = "units")]
    "UNITS",
    #[cfg(feature = "webhook")]
    "WEBHOOK",
    #[cfg(feature = "yaml")]
    "YAML",
    // A part of a component that a build may leave out is registered beside
    // it, so a caller can tell whether the build carries it.
    #[cfg(feature = "webhook-sign")]
    "WEBHOOK_SIGN",
];

/// The version of every component. The components are released in
/// lockstep during 0.x (SPEC 6), each at the workspace's version, which is
/// this crate's too; a test of the extension holds every component's manifest
/// to it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the engine counts as a module or a request that started, and a
/// module that did not, as its own headers spell them.
pub(crate) const SUCCESS: i32 = ext_php_rs::ffi::ZEND_RESULT_CODE_SUCCESS;
pub(crate) const FAILURE: i32 = ext_php_rs::ffi::ZEND_RESULT_CODE_FAILURE;

/// Registers each component's version when PHP starts the extension. PHP
/// refuses a constant only for a name in use, and then the module does not
/// start.
pub(crate) extern "C" fn startup(_type: i32, module_number: i32) -> i32 {
    let registered = COMPONENTS.iter().try_for_each(|component| {
        VERSION.register_constant(&format!("LUNARLIGHT_{component}_VERSION"), module_number)
    });
    registered.map_or(FAILURE, |()| SUCCESS)
}
