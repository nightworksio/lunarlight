//! The entry point PHP looks for when it loads the extension.
//!
//! The functions `#[php_module]` writes are exported by symbol for PHP alone,
//! so they live in a module of their own, out of the crate's public API.

mod started;

use ext_php_rs::prelude::*;

/// Makes `CARRIED` and `REGISTERED` of the one list of what the extension
/// carries, so that a component is added to it in one place.
macro_rules! carried {
    (
        components: [$($module:ident = $component:literal),+ $(,)?],
        parts: [$($part:literal),+ $(,)?],
    ) => {
        /// The components this build carries, and the parts of one that a
        /// build may leave out, by the name of each one's feature.
        pub(crate) const CARRIED: &[&str] = &[
            $(
                #[cfg(feature = $component)]
                $component,
            )+
            $(
                #[cfg(feature = $part)]
                $part,
            )+
        ];

        /// What registers the classes of each component the build carries.
        const REGISTERED: &[fn(ModuleBuilder) -> ModuleBuilder] = &[
            $(
                #[cfg(feature = $component)]
                crate::$module::register,
            )+
        ];
    };
}

carried! {
    components: [
        activitypub = "activitypub",
        backoff = "backoff",
        cassette = "cassette",
        cbor = "cbor",
        clock = "clock",
        codeowners = "codeowners",
        ical = "ical",
        config = "config",
        ci = "ci",
        token = "token",
        webpush = "webpush",
        crawl = "crawl",
        crypto = "crypto",
        csv = "csv",
        doctor = "doctor",
        egress = "egress",
        gateway = "gateway",
        glob = "glob",
        http = "http",
        ident = "ident",
        ip = "ip",
        json = "json",
        jsonld = "jsonld",
        named = "named",
        openid = "openid",
        shown = "shown",
        socket = "socket",
        sse = "sse",
        toml = "toml",
        units = "units",
        cloudevents = "cloudevents",
        codegen = "codegen",
        locale = "locale",
        mail = "mail",
        merge = "merge",
        messageformat = "messageformat",
        oauth = "oauth",
        problem = "problem",
        prose = "prose",
        redact = "redact",
        secret = "secret",
        statement = "statement",
        trace = "trace",
        schedule = "schedule",
        webhook = "webhook",
        yaml = "yaml",
    ],
    parts: ["crypto-rustcrypto", "egress-tokio", "webhook-sign"],
}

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
    let module = REGISTERED
        .iter()
        .fold(module, |module, register| register(module));
    #[cfg(debug_assertions)]
    let module = crate::fault::tests(module);
    #[cfg(debug_assertions)]
    let module = crate::fault::fatal::tests(module);
    #[cfg(debug_assertions)]
    let module = crate::unmet::tests(module);
    #[cfg(all(debug_assertions, says))]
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
