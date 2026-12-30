//! The version each component is registered with, as
//! `LUNARLIGHT_<COMPONENT>_VERSION`.
//!
//! Each component has a version of its own, and not the extension's, so
//! that a caller can ask whether a component is there and at which
//! version.

use ext_php_rs::constant::IntoConst;

use crate::module::{FAILURE, SUCCESS};

/// The components this build carries, by the name in their constant.
const COMPONENTS: &[&str] = &[
    #[cfg(feature = "activitypub")]
    "ACTIVITYPUB",
    #[cfg(feature = "backoff")]
    "BACKOFF",
    #[cfg(feature = "cassette")]
    "CASSETTE",
    #[cfg(feature = "cbor")]
    "CBOR",
    #[cfg(feature = "clock")]
    "CLOCK",
    #[cfg(feature = "cloudevents")]
    "CLOUDEVENTS",
    #[cfg(feature = "codegen")]
    "CODEGEN",
    #[cfg(feature = "codeowners")]
    "CODEOWNERS",
    #[cfg(feature = "ical")]
    "ICAL",
    #[cfg(feature = "config")]
    "CONFIG",
    #[cfg(feature = "ci")]
    "CI",
    #[cfg(feature = "token")]
    "TOKEN",
    #[cfg(feature = "webpush")]
    "WEBPUSH",
    #[cfg(feature = "crawl")]
    "CRAWL",
    #[cfg(feature = "crypto")]
    "CRYPTO",
    #[cfg(feature = "crypto-rustcrypto")]
    "CRYPTO_RUSTCRYPTO",
    #[cfg(feature = "csv")]
    "CSV",
    #[cfg(feature = "doctor")]
    "DOCTOR",
    #[cfg(feature = "egress")]
    "EGRESS",
    #[cfg(feature = "egress-tokio")]
    "EGRESS_TOKIO",
    #[cfg(feature = "gateway")]
    "GATEWAY",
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
    #[cfg(feature = "oauth")]
    "OAUTH",
    #[cfg(feature = "locale")]
    "LOCALE",
    #[cfg(feature = "mail")]
    "MAIL",
    #[cfg(feature = "merge")]
    "MERGE",
    #[cfg(feature = "messageformat")]
    "MESSAGEFORMAT",
    #[cfg(feature = "openid")]
    "OPENID",
    #[cfg(feature = "problem")]
    "PROBLEM",
    #[cfg(feature = "prose")]
    "PROSE",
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
    #[cfg(feature = "toml")]
    "TOML",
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

/// Registers each component's version when PHP starts the extension. PHP
/// refuses a constant only for a name in use, and then the module does not
/// start.
pub(crate) extern "C" fn startup(_type: i32, module_number: i32) -> i32 {
    let registered = COMPONENTS.iter().try_for_each(|component| {
        VERSION.register_constant(&format!("LUNARLIGHT_{component}_VERSION"), module_number)
    });
    registered.map_or(FAILURE, |()| SUCCESS)
}
