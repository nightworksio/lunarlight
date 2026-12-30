//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each component is behind a feature of its own name (SPEC 2.3), and
//! `Cargo.toml` says beside each feature what it carries.
//!
//! The classes of `redact`, `webhook`, `statement`, `locale`,
//! `messageformat`, `cassette`, `doctor` and `trace` are glue over
//! `lunarlight-bridge`, the surface of JSON and bytes every binding is a
//! layer over: each turns PHP's values into what the bridge reads and what
//! the bridge answers into PHP's, and names no engine. A port only PHP can
//! answer, an application's functions or client or the store a delivery is
//! accepted once by, is asked through the bridge's question loop, and
//! answered by the callable or the object PHP handed over. Every other
//! component is glue over its crate, which calls what PHP handed over as it
//! calls its own port.
//!
//! Every class of `trace` is under `Lunarlight\Native\<Component>\`; every
//! other class is under `Lunarlight\<Component>\`, as an application names,
//! catches and implements it whichever build it runs, and the extension
//! declares it itself: a refusal is a `Lunarlight\Webhook\Refused`, of the
//! reason and in the words the engine gives it. Each takes and gives what the
//! crate's API does, in PHP's values. Each component registers its version as
//! `LUNARLIGHT_<COMPONENT>_VERSION`, and a part of one that a build may leave
//! out its own beside it, as `LUNARLIGHT_WEBHOOK_SIGN_VERSION`.
//!
//! Nothing the extension holds can be printed. Its objects have no properties
//! but plain values, read-only, none of them can be serialised, and every
//! parameter that may carry a credential is a `SensitiveParameter`, so no
//! trace shows it. A panic, which none of its code makes on purpose, is thrown
//! as an `Error` that quotes nothing the panic said, the bridge's fault, and
//! the extension's panic hook writes nothing of it; a panic not the
//! extension's it hands to the hook before it (`fault`).
//!
//! Two objects of the extension are equal only where they are one object,
//! since what their properties show is not all they hold (`identity`).
//!
//! This is the one crate of the workspace that may hold `unsafe` (SPEC 2.1,
//! principle 6). It holds it only where PHP's memory is read or written
//! without a safe wrapper, and every block says why that is sound.

#[cfg(feature = "activitypub")]
mod activitypub;
#[cfg(any(
    feature = "codegen",
    feature = "glob",
    feature = "ical",
    feature = "secret"
))]
mod asked;
#[cfg(any(
    feature = "activitypub",
    feature = "oauth",
    feature = "token",
    feature = "webpush"
))]
mod at;
#[cfg(feature = "backoff")]
mod backoff;
#[cfg(any(
    feature = "crypto",
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
mod bridged;
#[cfg(any(
    feature = "cbor",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "named",
    feature = "schedule",
    feature = "secret",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
mod cases;
#[cfg(feature = "cassette")]
mod cassette;
#[cfg(feature = "cbor")]
mod cbor;
#[cfg(feature = "ci")]
mod ci;
#[cfg(feature = "clock")]
mod clock;
#[cfg(feature = "cloudevents")]
mod cloudevents;
#[cfg(feature = "codegen")]
mod codegen;
#[cfg(feature = "codeowners")]
mod codeowners;
#[cfg(feature = "config")]
mod config;
#[cfg(feature = "crawl")]
mod crawl;
#[cfg(feature = "crypto")]
mod crypto;
#[cfg(feature = "csv")]
mod csv;
#[cfg(feature = "doctor")]
mod doctor;
#[cfg(feature = "egress")]
mod egress;
#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
mod entries;
#[cfg(any(
    feature = "cbor",
    feature = "codegen",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "schedule",
    feature = "secret",
    feature = "toml",
    feature = "units",
    feature = "yaml"
))]
mod enumeration;
#[cfg(any(
    feature = "locale",
    feature = "messageformat",
    feature = "redact",
    feature = "statement",
    feature = "webhook"
))]
mod explanation;
#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "clock",
    feature = "codeowners",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "named",
    feature = "schedule",
    feature = "secret",
    feature = "shown",
    feature = "sse",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
mod failure;
mod fault;
#[cfg(feature = "gateway")]
mod gateway;
#[cfg(feature = "glob")]
mod glob;
#[cfg(feature = "http")]
mod http;
#[cfg(feature = "ical")]
mod ical;
#[cfg(feature = "ident")]
mod ident;
#[cfg(any(
    feature = "activitypub",
    feature = "backoff",
    feature = "cassette",
    feature = "cbor",
    feature = "ci",
    feature = "clock",
    feature = "cloudevents",
    feature = "codegen",
    feature = "codeowners",
    feature = "config",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "doctor",
    feature = "egress",
    feature = "gateway",
    feature = "glob",
    feature = "http",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "mail",
    feature = "merge",
    feature = "messageformat",
    feature = "named",
    feature = "oauth",
    feature = "problem",
    feature = "prose",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "shown",
    feature = "socket",
    feature = "sse",
    feature = "statement",
    feature = "token",
    feature = "toml",
    feature = "trace",
    feature = "units",
    feature = "webhook",
    feature = "webpush",
    feature = "yaml"
))]
mod identity;
#[cfg(any(feature = "messageformat", feature = "secret", feature = "webhook"))]
mod interface;
#[cfg(feature = "ip")]
mod ip;
#[cfg(feature = "json")]
mod json;
#[cfg(feature = "jsonld")]
mod jsonld;
#[cfg(any(feature = "merge", feature = "redact"))]
mod keys;
#[cfg(any(
    feature = "cassette",
    feature = "doctor",
    feature = "trace",
    feature = "webhook"
))]
mod lent;
#[cfg(feature = "locale")]
mod locale;
#[cfg(feature = "mail")]
mod mail;
#[cfg(feature = "merge")]
mod merge;
#[cfg(feature = "messageformat")]
mod messageformat;
mod module;
#[cfg(feature = "named")]
mod named;
mod number;
#[cfg(feature = "oauth")]
mod oauth;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "named",
    feature = "schedule",
    feature = "secret",
    feature = "webhook",
    feature = "webpush"
))]
mod php;
#[cfg(feature = "problem")]
mod problem;
mod property;
#[cfg(feature = "prose")]
mod prose;
#[cfg(feature = "redact")]
mod redact;
#[cfg(any(
    feature = "codeowners",
    feature = "csv",
    feature = "ical",
    feature = "merge",
    feature = "webpush"
))]
mod refused;
#[cfg(any(feature = "cbor", feature = "ident", feature = "ip", feature = "units"))]
mod says;
#[cfg(feature = "schedule")]
mod schedule;
#[cfg(feature = "secret")]
mod secret;
#[cfg(feature = "shown")]
mod shown;
#[cfg(feature = "socket")]
mod socket;
#[cfg(feature = "sse")]
mod sse;
#[cfg(feature = "statement")]
mod statement;
#[cfg(any(feature = "config", feature = "oauth", feature = "toml"))]
mod steps;
#[cfg(any(
    feature = "backoff",
    feature = "cbor",
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "csv",
    feature = "glob",
    feature = "ical",
    feature = "ident",
    feature = "ip",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "schedule",
    feature = "secret",
    feature = "sse",
    feature = "statement",
    feature = "toml",
    feature = "units",
    feature = "webhook",
    feature = "yaml"
))]
mod thrown;
#[cfg(any(
    feature = "backoff",
    feature = "clock",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
mod time;
#[cfg(feature = "token")]
mod token;
#[cfg(feature = "toml")]
mod toml;
#[cfg(feature = "trace")]
mod trace;
#[cfg(feature = "units")]
mod units;
#[cfg(debug_assertions)]
mod unmet;
mod version;
#[cfg(feature = "webhook")]
mod webhook;
#[cfg(feature = "webpush")]
mod webpush;
#[cfg(feature = "yaml")]
mod yaml;
#[cfg(any(feature = "ical", feature = "schedule"))]
mod zone;
