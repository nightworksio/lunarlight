//! The entry point PHP looks for when it loads the extension.
//!
//! The functions `#[php_module]` writes are exported by symbol for PHP alone,
//! so they live in a module of their own, out of the crate's public API.

mod started;

use ext_php_rs::prelude::*;

/// The extension as PHP loads it: its name, which `extension_loaded()`
/// answers to, the versions it registers when it starts, the thread it
/// marks as each request starts, for the panic hook to read, and the
/// classes of every component it was built with, each registered through
/// `identity`, whose objects are equal to themselves alone.
#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .name("lunarlight")
        .startup_function(startup)
        .request_startup_function(crate::fault::request_started);
    #[cfg(feature = "activitypub")]
    let module = crate::activitypub::register(module);
    #[cfg(feature = "backoff")]
    let module = crate::backoff::register(module);
    #[cfg(feature = "cassette")]
    let module = crate::cassette::register(module);
    #[cfg(feature = "cbor")]
    let module = crate::cbor::register(module);
    #[cfg(feature = "clock")]
    let module = crate::clock::register(module);
    #[cfg(feature = "codeowners")]
    let module = crate::codeowners::register(module);
    #[cfg(feature = "ical")]
    let module = crate::ical::register(module);
    #[cfg(feature = "config")]
    let module = crate::config::register(module);
    #[cfg(feature = "ci")]
    let module = crate::ci::register(module);
    #[cfg(feature = "token")]
    let module = crate::token::register(module);
    #[cfg(feature = "webpush")]
    let module = crate::webpush::register(module);
    #[cfg(feature = "crawl")]
    let module = crate::crawl::register(module);
    #[cfg(feature = "crypto")]
    let module = crate::crypto::register(module);
    #[cfg(feature = "csv")]
    let module = crate::csv::register(module);
    #[cfg(feature = "doctor")]
    let module = crate::doctor::register(module);
    #[cfg(feature = "egress")]
    let module = crate::egress::register(module);
    #[cfg(feature = "gateway")]
    let module = crate::gateway::register(module);
    #[cfg(feature = "glob")]
    let module = crate::glob::register(module);
    #[cfg(feature = "http")]
    let module = crate::http::register(module);
    #[cfg(feature = "ident")]
    let module = crate::ident::register(module);
    #[cfg(feature = "ip")]
    let module = crate::ip::register(module);
    #[cfg(feature = "json")]
    let module = crate::json::register(module);
    #[cfg(feature = "jsonld")]
    let module = crate::jsonld::register(module);
    #[cfg(feature = "named")]
    let module = crate::named::register(module);
    #[cfg(feature = "openid")]
    let module = crate::openid::register(module);
    #[cfg(feature = "shown")]
    let module = crate::shown::register(module);
    #[cfg(feature = "socket")]
    let module = crate::socket::register(module);
    #[cfg(feature = "sse")]
    let module = crate::sse::register(module);
    #[cfg(feature = "toml")]
    let module = crate::toml::register(module);
    #[cfg(feature = "units")]
    let module = crate::units::register(module);
    #[cfg(feature = "cloudevents")]
    let module = crate::cloudevents::register(module);
    #[cfg(feature = "codegen")]
    let module = crate::codegen::register(module);
    #[cfg(feature = "locale")]
    let module = crate::locale::register(module);
    #[cfg(feature = "mail")]
    let module = crate::mail::register(module);
    #[cfg(feature = "merge")]
    let module = crate::merge::register(module);
    #[cfg(feature = "messageformat")]
    let module = crate::messageformat::register(module);
    #[cfg(feature = "oauth")]
    let module = crate::oauth::register(module);
    #[cfg(feature = "problem")]
    let module = crate::problem::register(module);
    #[cfg(feature = "prose")]
    let module = crate::prose::register(module);
    #[cfg(feature = "redact")]
    let module = crate::redact::register(module);
    #[cfg(feature = "secret")]
    let module = crate::secret::register(module);
    #[cfg(feature = "statement")]
    let module = crate::statement::register(module);
    #[cfg(feature = "trace")]
    let module = crate::trace::register(module);
    #[cfg(feature = "schedule")]
    let module = crate::schedule::register(module);
    #[cfg(feature = "webhook")]
    let module = crate::webhook::register(module);
    #[cfg(feature = "yaml")]
    let module = crate::yaml::register(module);
    #[cfg(debug_assertions)]
    let module = crate::fault::tests(module);
    #[cfg(debug_assertions)]
    let module = crate::unmet::tests(module);
    #[cfg(all(
        debug_assertions,
        any(feature = "cbor", feature = "ident", feature = "ip", feature = "units")
    ))]
    let module = crate::enumeration::tests(module);
    module
}

/// What the engine counts as a module or a request that started, and a
/// module that did not, as its own headers spell them.
pub(crate) const SUCCESS: i32 = ext_php_rs::ffi::ZEND_RESULT_CODE_SUCCESS;
pub(crate) const FAILURE: i32 = ext_php_rs::ffi::ZEND_RESULT_CODE_FAILURE;

/// What the extension does when PHP starts it: sets the hooks that tell a
/// panic as a fault, gives every class the handler that compares its objects
/// by identity, registers the interfaces an application implements and the
/// enums whose cases have methods, then each component's version.
///
/// PHP refuses a class only for a name in use, and then the module does not
/// start; nor does it where starting it panicked, which no step does on
/// purpose.
extern "C" fn startup(kind: i32, module_number: i32) -> i32 {
    crate::fault::unwound(|| started::started(kind, module_number)).unwrap_or(FAILURE)
}
