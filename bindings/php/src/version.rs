//! The version each component is registered with, as
//! `LUNARLIGHT_<COMPONENT>_VERSION`.
//!
//! A package asks for its own component's version and not for the
//! extension's, because an extension of another version may answer
//! differently, and the package then answers with its own code.

use ext_php_rs::constant::IntoConst;

/// The components this build carries, by the name in their constant.
const COMPONENTS: &[&str] = &[
    #[cfg(feature = "locale")]
    "LOCALE",
    #[cfg(feature = "messageformat")]
    "MESSAGEFORMAT",
    #[cfg(feature = "redact")]
    "REDACT",
    #[cfg(feature = "statement")]
    "STATEMENT",
    #[cfg(feature = "webhook")]
    "WEBHOOK",
];

/// The version of every component. The components are released in
/// lockstep during 0.x (SPEC 6), each at the workspace's version, which is
/// this crate's too; a test of the extension holds every component's manifest
/// to it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the engine counts as a module that started, and one that did not.
const SUCCESS: i32 = 0;
const FAILURE: i32 = -1;

/// Registers each component's version when PHP starts the extension.
pub(crate) extern "C" fn startup(_type: i32, module_number: i32) -> i32 {
    for component in COMPONENTS {
        let name = format!("LUNARLIGHT_{component}_VERSION");
        if VERSION.register_constant(&name, module_number).is_err() {
            return FAILURE;
        }
    }
    SUCCESS
}
