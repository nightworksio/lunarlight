//! The entry point PHP looks for when it loads the extension.
//!
//! The functions `#[php_module]` writes are exported by symbol for PHP alone,
//! so they live in a module of their own, out of the crate's public API.

use ext_php_rs::prelude::*;

/// The extension as PHP loads it: its name, which `extension_loaded()`
/// answers to, the versions it registers when it starts, and the classes of
/// every component it was built with.
#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    let module = module.name("lunarlight").startup_function(startup);
    #[cfg(feature = "locale")]
    let module = crate::locale::register(module);
    #[cfg(feature = "messageformat")]
    let module = crate::messageformat::register(module);
    #[cfg(feature = "redact")]
    let module = crate::redact::register(module);
    #[cfg(feature = "statement")]
    let module = crate::statement::register(module);
    #[cfg(feature = "webhook")]
    let module = crate::webhook::register(module);
    module
}

/// What the extension does when PHP starts it: registers the exception
/// classes of its own, the interfaces an application implements and the
/// enums whose cases have methods, then each component's version.
extern "C" fn startup(kind: i32, module_number: i32) -> i32 {
    #[cfg(any(feature = "messageformat", feature = "statement"))]
    let exceptions: &[crate::failure::Exception] = &[
        #[cfg(feature = "messageformat")]
        crate::messageformat::UNREADABLE,
        #[cfg(feature = "messageformat")]
        crate::messageformat::UNEVALUABLE,
        #[cfg(feature = "statement")]
        crate::statement::UNREADABLE,
    ];
    #[cfg(any(feature = "messageformat", feature = "statement"))]
    if exceptions
        .iter()
        .any(|exception| exception.register().is_err())
    {
        return crate::version::FAILURE;
    }
    #[cfg(feature = "locale")]
    if crate::locale::startup().is_err() {
        return crate::version::FAILURE;
    }
    #[cfg(feature = "webhook")]
    if crate::webhook::startup().is_err() {
        return crate::version::FAILURE;
    }
    crate::version::startup(kind, module_number)
}
