//! Lets the extension leave PHP's own functions to be found when PHP loads it,
//! and names the builds each helper the components share is in.
//!
//! An extension calls into the PHP that loads it, and is not linked against
//! any one PHP. Linux leaves the undefined names of a shared library to the
//! loader by default; macOS has to be told.
//!
//! A helper is built where a component that calls it is, so that a build of
//! one component alone carries no code nothing calls. The components that
//! call each are written here once, under a name the sources gate it by:
//! `#[cfg(failure_call)]` stands for a build that carries any component
//! `failure_call` names. The name is the module's and the helper's, or the
//! module's alone where it gates the whole of it.

/// Makes `helpers`, which tells cargo each name, and sets it where the build
/// carries any of the components beside it.
macro_rules! shared {
    ($($helper:ident: [$($component:literal),+ $(,)?],)+) => {
        /// Names the builds each shared helper is in.
        fn helpers() {
            $(
                println!("cargo::rustc-check-cfg=cfg({})", stringify!($helper));
                if cfg!(any($(feature = $component),+)) {
                    println!("cargo::rustc-cfg={}", stringify!($helper));
                }
            )+
        }
    };
}

shared! {
    asked: ["codegen", "glob", "ical", "secret"],
    calling: [
        "backoff", "cbor", "clock", "codegen", "codeowners", "crawl", "csv", "glob",
        "ical", "ident", "ip", "locale", "merge", "messageformat", "named", "openid",
        "schedule", "secret", "sse", "statement", "toml", "units", "yaml",
    ],
    calling_array: ["http", "named", "redact", "webhook"],
    calling_callable: ["codegen", "glob", "ical", "messageformat", "secret"],
    calling_class: ["backoff", "clock", "ical", "openid", "schedule", "secret"],
    calling_method: ["backoff", "clock", "ical", "messageformat", "openid", "schedule", "secret"],
    case_answer: [
        "cbor", "codegen", "crypto", "ident", "ip", "locale", "named", "openid",
        "statement", "units",
    ],
    case_argument: ["codegen", "crypto", "locale", "named", "openid", "statement"],
    case_argument_of_text: ["codegen", "locale", "named"],
    case_argument_or_none: ["codegen", "locale", "openid"],
    case_called_on: [
        "cbor", "codegen", "crypto", "ident", "ip", "locale", "named", "openid",
        "units",
    ],
    cases: [
        "cbor", "glob", "ical", "ident", "ip", "locale", "named", "openid", "schedule",
        "secret", "statement", "toml", "units", "yaml",
    ],
    cases_alone: ["codegen", "glob", "http", "ical", "schedule", "secret", "toml", "yaml"],
    cases_with_methods: [
        "cbor", "codegen", "crypto", "glob", "ical", "ident", "ip", "openid",
        "schedule", "secret", "toml", "units", "yaml",
    ],
    crypto_drawing_or: ["activitypub", "gateway", "oauth", "token", "webpush"],
    decoded: ["crypto", "redact", "statement"],
    entry_invalid_argument: ["cbor", "crypto", "http", "locale", "messageformat", "redact"],
    entry_json_serializable: ["backoff", "redact", "secret"],
    entry_runtime_exception: [
        "codegen", "codeowners", "crawl", "crypto", "csv", "glob", "http", "ical",
        "ident", "ip", "json", "jsonld", "merge", "messageformat", "openid", "redact",
        "schedule", "secret", "sse", "toml", "units", "yaml",
    ],
    entry_unexpected_value: ["backoff", "cassette", "statement"],
    enumeration: [
        "cbor", "codegen", "glob", "ical", "ident", "ip", "schedule", "secret", "toml",
        "units", "yaml",
    ],
    failure: [
        "backoff", "cbor", "clock", "codeowners", "crawl", "csv", "glob", "ical",
        "ident", "ip", "locale", "merge", "messageformat", "named", "openid",
        "schedule", "secret", "shown", "sse", "statement", "toml", "units", "yaml",
    ],
    failure_call: ["backoff", "clock", "ical", "named", "openid", "redact", "schedule", "secret"],
    failure_cased: ["crypto", "ical", "mail", "toml", "webhook"],
    failure_failed: [
        "backoff", "cbor", "clock", "codegen", "codeowners", "crawl", "csv", "glob",
        "ical", "ident", "ip", "json", "jsonld", "locale", "merge", "messageformat",
        "named", "openid", "problem", "redact", "schedule", "secret", "sse",
        "statement", "toml", "units", "yaml",
    ],
    failure_new: ["backoff", "clock", "ical", "openid", "schedule", "secret"],
    failure_thrown: [
        "backoff", "clock", "codegen", "glob", "ical", "messageformat", "named",
        "openid", "redact", "schedule", "secret",
    ],
    failure_type_error: [
        "backoff", "clock", "codegen", "crawl", "csv", "glob", "ical", "json", "jsonld",
        "locale", "merge", "messageformat", "named", "openid", "problem", "redact",
        "schedule", "secret", "toml", "yaml",
    ],
    failure_uncased: [
        "cbor", "codegen", "codeowners", "crawl", "crypto", "csv", "glob", "ical",
        "ident", "ip", "json", "locale", "merge", "openid", "schedule", "secret", "sse",
        "toml", "units", "yaml",
    ],
    failure_unmet: [
        "backoff", "cassette", "cbor", "clock", "codegen", "crypto", "glob", "http",
        "ical", "ident", "ip", "json", "locale", "messageformat", "named", "openid",
        "redact", "schedule", "secret", "statement", "toml", "trace", "units",
    ],
    failure_value_error: [
        "backoff", "cbor", "clock", "codegen", "codeowners", "crawl", "csv", "glob",
        "ical", "json", "jsonld", "merge", "messageformat", "named", "openid",
        "problem", "redact", "schedule", "secret", "shown", "sse", "statement", "toml",
        "units", "yaml",
    ],
    fault_caught: [
        "backoff", "cbor", "codegen", "codeowners", "crawl", "csv", "glob", "ical",
        "ident", "ip", "json", "jsonld", "locale", "merge", "messageformat", "named",
        "openid", "problem", "redact", "schedule", "secret", "sse", "statement", "toml",
        "units", "yaml",
    ],
    http_answered_number: ["activitypub", "ci", "gateway", "mail", "oauth"],
    http_kind: ["cassette", "ci", "oauth"],
    identity: [
        "activitypub", "backoff", "cassette", "cbor", "ci", "clock", "cloudevents",
        "codegen", "codeowners", "config", "crawl", "crypto", "csv", "doctor", "egress",
        "gateway", "glob", "http", "ical", "ident", "ip", "json", "jsonld", "locale",
        "mail", "merge", "messageformat", "named", "oauth", "openid", "problem",
        "prose", "redact", "schedule", "secret", "shown", "socket", "sse", "statement",
        "token", "toml", "trace", "units", "webpush", "yaml",
    ],
    interface: ["messageformat", "secret", "webhook"],
    interface_declared: ["http", "messageformat", "webhook"],
    mirrored: [
        "backoff", "codegen", "codeowners", "config", "crawl", "crypto", "csv", "http",
        "ical", "ident", "ip", "json", "mail", "merge", "named", "oauth", "problem",
        "schedule", "units", "webpush", "yaml",
    ],
    mirrored_case_of: ["backoff", "cbor", "crypto", "ident", "ip", "units"],
    number_count: [
        "cbor", "codeowners", "crawl", "crypto", "csv", "glob", "http", "ical", "json",
        "jsonld", "merge", "named", "problem", "secret", "shown", "sse", "toml",
        "units", "yaml",
    ],
    number_limit: [
        "cbor", "codeowners", "crawl", "crypto", "csv", "glob", "http", "ical", "json",
        "jsonld", "merge", "sse", "toml", "yaml",
    ],
    number_whole: [
        "backoff", "cbor", "codeowners", "crawl", "crypto", "csv", "glob", "http",
        "ical", "json", "jsonld", "locale", "merge", "messageformat", "named",
        "problem", "redact", "secret", "shown", "sse", "toml", "yaml",
    ],
    php: ["backoff", "clock", "ical", "named", "openid", "schedule", "secret", "webpush"],
    php_bytes: ["backoff", "clock", "ical", "named", "openid", "redact", "schedule", "secret"],
    php_text: ["backoff", "clock", "ical", "openid", "redact", "schedule", "secret"],
    php_throws: [
        "backoff", "clock", "http", "ical", "named", "openid", "redact", "schedule",
        "secret",
    ],
    php_values: [
        "backoff", "clock", "http", "ical", "named", "openid", "redact", "schedule",
        "secret",
    ],
    problem_explained: [
        "codegen", "codeowners", "crawl", "crypto", "csv", "http", "ical", "ident",
        "json", "jsonld", "locale", "merge", "messageformat", "openid", "redact",
        "schedule", "sse", "statement", "yaml",
    ],
    problem_made: [
        "activitypub", "ci", "codeowners", "config", "gateway", "ical", "mail",
        "messageformat", "oauth", "openid", "redact", "statement", "token", "toml",
        "webpush",
    ],
    refused: ["codeowners", "csv", "ical", "merge", "webpush"],
    refused_by_name: ["codeowners", "csv", "ical", "merge"],
    says: ["cbor", "ident", "ip", "units"],
    signed_at: ["activitypub", "oauth", "token", "webpush"],
    steps: ["config", "oauth", "toml"],
    thrown: [
        "backoff", "cbor", "codegen", "codeowners", "crawl", "csv", "glob", "ical",
        "ident", "ip", "locale", "merge", "messageformat", "openid", "schedule",
        "secret", "sse", "statement", "toml", "units", "yaml",
    ],
    thrown_constructed: ["locale", "messageformat", "openid", "redact"],
    thrown_made: [
        "backoff", "cbor", "codegen", "codeowners", "crawl", "crypto", "csv", "glob",
        "ical", "ident", "ip", "json", "jsonld", "locale", "merge", "messageformat",
        "openid", "redact", "schedule", "secret", "sse", "statement", "toml", "units",
        "yaml",
    ],
    thrown_made_by_factories: [
        "backoff", "codegen", "codeowners", "crawl", "crypto", "glob", "ical", "ident",
        "ip", "json", "jsonld", "problem", "redact", "schedule", "secret", "sse",
        "units", "yaml",
    ],
    thrown_never_made: [
        "activitypub", "config", "gateway", "ical", "mail", "oauth", "schedule",
        "token", "toml", "webpush", "yaml",
    ],
    thrown_said: [
        "cbor", "codeowners", "config", "crawl", "crypto", "csv", "glob", "ical",
        "ident", "ip", "json", "jsonld", "merge", "messageformat", "schedule", "secret",
        "sse", "statement", "toml", "trace", "units", "webhook-sign", "yaml",
    ],
    thrown_unmade: [
        "backoff", "cbor", "codegen", "codeowners", "crawl", "crypto", "csv", "glob",
        "ical", "ident", "ip", "json", "jsonld", "merge", "messageformat", "problem",
        "redact", "schedule", "secret", "sse", "statement", "toml", "units", "yaml",
    ],
    thrown_unmade_object: ["crypto", "egress-tokio", "http", "mail", "yaml"],
    time_date: ["clock", "http", "ical", "openid", "schedule", "secret"],
    time_given: ["clock", "http", "ical", "schedule", "secret"],
    time_told: [
        "activitypub", "backoff", "http", "openid", "redact", "schedule", "token",
        "webpush",
    ],
}

fn main() {
    if cfg!(target_os = "macos") {
        println!("cargo::rustc-cdylib-link-arg=-undefined");
        println!("cargo::rustc-cdylib-link-arg=dynamic_lookup");
    }
    helpers();
}
