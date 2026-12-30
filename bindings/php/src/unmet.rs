//! A function a test calls, in a build with debug assertions alone, that
//! throws each error no well-made call meets.
//!
//! Such an error is made by a `#[cold]` constructor a call passes to
//! `ok_or_else` or `map_err` by its name, so a call that succeeds makes
//! nothing of it. No call PHP can make reaches one, so the function makes
//! each once, by its place in the list, for the test to read what it says.

use ext_php_rs::args::Arg;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

/// The function, under `Lunarlight\Native\Tests\`.
pub(crate) fn tests(module: ModuleBuilder) -> ModuleBuilder {
    module.function(
        FunctionBuilder::new("Lunarlight\\Native\\Tests\\unmet", unmet)
            .arg(Arg::new("at", DataType::Long))
            .returns(DataType::False, false, false),
    )
}

/// Throws the error at `$at` of the list, or answers `false` past its end.
extern "C" fn unmet(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let mut at = Arg::new("at", DataType::Long);
        if call.parser().arg(&mut at).parse().is_err() {
            return;
        }
        let at = at.val::<i64>().and_then(|at| usize::try_from(at).ok());
        match at.and_then(|at| shared().into_iter().chain(own()).nth(at)) {
            Some(thrown) => thrown.throw(),
            None => answered.set_bool(false),
        }
    });
}

#[cfg(any(feature = "backoff", feature = "crypto"))]
/// An `Error` that says `message`, for a constructor that makes no
/// exception of its own.
fn said(message: String) -> PhpException {
    PhpException::new(message, 0, ext_php_rs::zend::ce::error())
}

/// Each error several components share, in the order the test lists them, of
/// the components the build carries.
fn shared() -> Vec<PhpException> {
    vec![
        #[cfg(any(
            feature = "backoff",
            feature = "cassette",
            feature = "cbor",
            feature = "clock",
            feature = "codegen",
            feature = "crypto",
            feature = "glob",
            feature = "http",
            feature = "ical",
            feature = "ident",
            feature = "ip",
            feature = "json",
            feature = "locale",
            feature = "messageformat",
            feature = "named",
            feature = "redact",
            feature = "schedule",
            feature = "secret",
            feature = "statement",
            feature = "toml",
            feature = "trace",
            feature = "units",
            feature = "webhook"
        ))]
        crate::failure::unmet(("a test", "it was asked")),
        #[cfg(any(feature = "locale", feature = "statement"))]
        crate::failure::no_case(("a test", "none")),
        #[cfg(any(
            feature = "cbor",
            feature = "codegen",
            feature = "codeowners",
            feature = "crawl",
            feature = "crypto",
            feature = "csv",
            feature = "glob",
            feature = "ical",
            feature = "ident",
            feature = "ip",
            feature = "json",
            feature = "locale",
            feature = "merge",
            feature = "schedule",
            feature = "secret",
            feature = "sse",
            feature = "toml",
            feature = "units",
            feature = "webhook",
            feature = "yaml"
        ))]
        crate::failure::uncased("a kind"),
        #[cfg(any(
            feature = "backoff",
            feature = "clock",
            feature = "codegen",
            feature = "glob",
            feature = "ical",
            feature = "messageformat",
            feature = "redact",
            feature = "schedule",
            feature = "secret",
            feature = "webhook"
        ))]
        crate::failure::thrown(),
        #[cfg(any(
            feature = "locale",
            feature = "messageformat",
            feature = "redact",
            feature = "webhook"
        ))]
        crate::thrown::no_object(),
        #[cfg(any(
            feature = "cbor",
            feature = "codeowners",
            feature = "crawl",
            feature = "crypto",
            feature = "csv",
            feature = "glob",
            feature = "http",
            feature = "ical",
            feature = "json",
            feature = "jsonld",
            feature = "merge",
            feature = "named",
            feature = "problem",
            feature = "secret",
            feature = "shown",
            feature = "sse",
            feature = "units",
            feature = "yaml"
        ))]
        crate::number::below(("a test", -1)),
    ]
}

/// Each error of one component alone, in the order the test lists them, of
/// the components the build carries.
fn own() -> Vec<PhpException> {
    vec![
        #[cfg(feature = "backoff")]
        said(crate::backoff::unread("breaker")),
        #[cfg(feature = "crypto")]
        said(crate::crypto::ungiven().to_string()),
        #[cfg(feature = "crypto")]
        crate::crypto::uncased_algorithm(lunarlight_crypto::Algorithm::HmacSha256),
        #[cfg(feature = "schedule")]
        crate::schedule::no_weekday(7),
        #[cfg(feature = "schedule")]
        crate::schedule::no_time([2026, 2, 30, 0, 0, 0]),
        #[cfg(feature = "merge")]
        crate::merge::apart("left"),
        #[cfg(feature = "problem")]
        crate::problem::unexplained(""),
        #[cfg(feature = "codegen")]
        crate::codegen::no_indent(256),
        #[cfg(feature = "codegen")]
        crate::codegen::no_bound(-1),
        #[cfg(feature = "jsonld")]
        crate::jsonld::seconds_below(-1),
        #[cfg(feature = "jsonld")]
        crate::jsonld::nanoseconds_past(1_000_000_000),
    ]
}
