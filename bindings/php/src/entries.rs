//! The classes of PHP's own extensions that the extension's classes extend
//! and implement: SPL's exceptions, which a refusal extends as it does in
//! every language, and ext/json's `JsonSerializable`, which `json_encode`
//! asks a value for what to write through.
//!
//! Each is read from the static its extension exports, as PHP's own
//! extensions read them, once that extension has started.

use ext_php_rs::zend::ClassEntry;

#[cfg(any(
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "glob",
    feature = "http",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "merge",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
/// SPL's `RuntimeException`, for a refusal of what happened at run time.
pub(crate) fn runtime_exception() -> &'static ClassEntry {
    // SAFETY: SPL is part of every PHP, and starts before any extension
    // php.ini loads, so the static has been written before the extension
    // reads it. SPL points it at the class it registered, which lives until
    // PHP shuts down, and never writes it again: `registered` asks that.
    unsafe { registered(spl_ce_RuntimeException) }
}

#[cfg(any(
    feature = "cbor",
    feature = "crypto",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "redact"
))]
/// SPL's `InvalidArgumentException`, for a refusal of what a caller handed
/// over.
pub(crate) fn invalid_argument_exception() -> &'static ClassEntry {
    // SAFETY: as `runtime_exception`'s: SPL wrote the static before any
    // extension php.ini loads starts, at the class it registered, which
    // lives until PHP shuts down, and never writes it again.
    unsafe { registered(spl_ce_InvalidArgumentException) }
}

#[cfg(any(feature = "backoff", feature = "cassette", feature = "statement"))]
/// SPL's `UnexpectedValueException`, for a value read from elsewhere that
/// is not what it was taken for.
pub(crate) fn unexpected_value_exception() -> &'static ClassEntry {
    // SAFETY: as `runtime_exception`'s: SPL wrote the static before any
    // extension php.ini loads starts, at the class it registered, which
    // lives until PHP shuts down, and never writes it again.
    unsafe { registered(spl_ce_UnexpectedValueException) }
}

#[cfg(feature = "redact")]
/// SPL's `OverflowException`, for a value larger than is read.
pub(crate) fn overflow_exception() -> &'static ClassEntry {
    // SAFETY: as `runtime_exception`'s: SPL wrote the static before any
    // extension php.ini loads starts, at the class it registered, which
    // lives until PHP shuts down, and never writes it again.
    unsafe { registered(spl_ce_OverflowException) }
}

#[cfg(any(feature = "backoff", feature = "redact", feature = "secret"))]
/// `JsonSerializable`, which ext/json registers before any extension that is
/// loaded with `extension=` starts, and which `json_encode` asks a value for
/// what to write through.
pub(crate) fn json_serializable() -> &'static ClassEntry {
    // SAFETY: a static that ext/json sets when it starts, before this
    // extension starts, and never after. It points at the interface ext/json
    // registered, which lives until PHP shuts down: `registered` asks that.
    unsafe { registered(php_json_serializable_ce) }
}

/// The class `entry` points at, which an extension PHP starts before this
/// one registered and exports. Each caller reads its pointer from that
/// extension's static, once the extension has written it.
///
/// # Safety
///
/// `entry` points at a class an extension registered, which lives until
/// PHP shuts down, and nothing writes through it while the reference is
/// held: an extension's exported class entry, read after that extension
/// started, is one.
pub(crate) unsafe fn registered(entry: *mut ClassEntry) -> &'static ClassEntry {
    // SAFETY: the caller hands a pointer to a registered class, which lives
    // until PHP shuts down and is not written through, as this function's
    // contract asks.
    unsafe { &*entry }
}

// The class entries SPL and ext/json export, as PHP's own extensions read
// them. A loaded extension's undefined symbols are PHP's, found when it is
// loaded.
unsafe extern "C" {
    #[cfg(any(
        feature = "codegen",
        feature = "codeowners",
        feature = "crawl",
        feature = "crypto",
        feature = "csv",
        feature = "glob",
        feature = "http",
        feature = "ical",
        feature = "ident",
        feature = "ip",
        feature = "json",
        feature = "jsonld",
        feature = "merge",
        feature = "messageformat",
        feature = "redact",
        feature = "schedule",
        feature = "secret",
        feature = "sse",
        feature = "toml",
        feature = "units",
        feature = "webhook",
        feature = "yaml"
    ))]
    static spl_ce_RuntimeException: *mut ClassEntry;
    #[cfg(any(
        feature = "cbor",
        feature = "crypto",
        feature = "http",
        feature = "locale",
        feature = "messageformat",
        feature = "redact"
    ))]
    static spl_ce_InvalidArgumentException: *mut ClassEntry;
    #[cfg(feature = "redact")]
    static spl_ce_OverflowException: *mut ClassEntry;
    #[cfg(any(feature = "backoff", feature = "cassette", feature = "statement"))]
    static spl_ce_UnexpectedValueException: *mut ClassEntry;
    // ext/json's, which is part of every PHP this extension builds against:
    // json cannot be left out of PHP 8.
    #[cfg(any(feature = "backoff", feature = "redact", feature = "secret"))]
    static php_json_serializable_ce: *mut ClassEntry;
}
