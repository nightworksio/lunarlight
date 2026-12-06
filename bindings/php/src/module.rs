//! The entry point PHP looks for when it loads the extension.
//!
//! The functions `#[php_module]` writes are exported by symbol for PHP alone,
//! so they live in a module of their own, out of the crate's public API.

use ext_php_rs::prelude::*;

/// The extension as PHP loads it: its name, which `extension_loaded()`
/// answers to, and the versions it registers when it starts.
#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    module
        .name("lunarlight")
        .startup_function(crate::version::startup)
}
