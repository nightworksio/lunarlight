//! Bindings: the engines of Lunarlight as a PHP extension, `ext-lunarlight`.
//!
//! Each component is behind a feature of its own name (SPEC 2.3):
//!
//! - `activitypub`: the documents a server is found and known by, read
//!   within bounds, what an inbox checks of a delivery, a delivery signed,
//!   and WebFinger and NodeInfo asked, read and written;
//! - `backoff`: how long to wait before trying again, a circuit breaker,
//!   and a token bucket, each a value a store keeps;
//! - `cassette`: recorded HTTP exchanges, read, scrubbed of every credential,
//!   played back to a test, and recorded through the application's own
//!   client;
//! - `cbor`: CBOR read within bounds, in the one canonical form CTAP2 writes;
//! - `ci`: the CI a job runs in, the ID token it hands the job or the
//!   request that asks for it, and JSON on one line of a log that no runner
//!   reads a command in;
//! - `clock`: the interface a component is told the time through, the
//!   host's clock, and one that stands still for a test;
//! - `codegen`: what a code generator writes for each language: names
//!   cased and kept clear of reserved words, literals that read back as
//!   their text, indented lines with comments nothing in them can end, and
//!   a client's types from a JSON Schema;
//! - `codeowners`: a CODEOWNERS file read as GitHub, GitLab or Forgejo
//!   reads it, the owners of a path, and each line the forge skips with its
//!   reason;
//! - `config`: a `.env`, an INI file and a PHP array edited a value at a
//!   time with every other byte as it was, a value at a path of any format,
//!   and the regions of a file others own;
//! - `csv`: a file a person uploads or downloads, read within bounds in
//!   the encoding and with the delimiter found, and written with every
//!   cell a spreadsheet would run as a formula guarded;
//! - `crawl`: a robots.txt read as RFC 9309 reads it, within bounds, and
//!   sitemaps read and written;
//! - `crypto`: hashes, HMACs under a key held as a secret, and digests of
//!   framed parts read as buckets, each computed as every language
//!   computes it, bytes written and read in base64 and hex, and values
//!   sealed and opened, under a shared key with aws-lc, in a sealed box,
//!   as a push message and as a coded body, and secrets agreed on P-256;
//! - `crypto-rustcrypto`: `crypto`, and a certificate and its private key
//!   written in a PKCS#12 bundle, as the adapter writes it in pure Rust;
//! - `doctor`: what the checks of a project's own setup found, as one
//!   report for a person, for a program and for a CI;
//! - `egress`: the policy every connection is held to;
//! - `egress-tokio`: `egress`, `socket`, and a blocking WebSocket under it;
//! - `gateway`: Discord's Gateway and Slack's Socket Mode as sessions that
//!   do no I/O, told the time and each frame, answering what to do next;
//! - `glob`: globs over paths matched in bounded time, what each wildcard
//!   took of a path and the path written back from it, and paths kept
//!   below their root;
//! - `http`: HTTP's values, from headers and credentials to byte ranges;
//! - `ical`: iCalendar files read within bounds, their events expanded on
//!   the wall clock of their zone, their alarms and the time they take, and
//!   files written so that nothing in a value starts a property;
//! - `ident`: identifiers a business is given, each read in its one form;
//! - `ip`: IP addresses and the ranges they are listed in, each read one
//!   way and written one way;
//! - `json`: JSON read into a tree that knows the bytes of every value,
//!   edited by path with every other byte kept, written compactly, laid out
//!   or canonically, and JSON-RPC's envelopes written and read;
//! - `jsonld`: the JSON-LD a web page holds, found as a browser finds it,
//!   ISO 8601 durations, and JSON written into a script;
//! - `named`: the known name a misspelt one most likely meant, and a name
//!   split into its words and written in a case;
//! - `shown`: text from elsewhere, written so that a terminal or a log
//!   shows what it is;
//! - `schedule`: when a cron expression fires and whether quiet hours
//!   hold, on every day or on chosen days of the week, read on the wall
//!   clock of a time zone, the nights the clocks change included;
//! - `secret`: a secret, with when it expires where it is issued for a
//!   time, a text with secrets in it, and the withholder that keeps
//!   credentials out of another service's words;
//! - `socket`: a WebSocket's frames, close codes, handshake and dial;
//! - `sse`: Server-Sent Events read from a connection's chunks within
//!   bounds, written so that nothing in an event starts a field, and the
//!   state a reconnection resumes from;
//! - `token`: short signed tokens for a purpose, with an expiry, tokens kept
//!   as their hash, one-time codes, and the codes of an authenticator app;
//! - `toml`: a TOML file read within bounds, and edited a value at a time
//!   with every other byte of it as it was;
//! - `units`: sizes in bytes in decimal and binary units, and lengths of
//!   time and rates in words, each unit by its own symbol;
//! - `yaml`: YAML a stranger wrote, read within bounds into the values the
//!   core schema of YAML 1.2 says it holds, and a file of settings edited
//!   one scalar at a time with every other byte kept;
//! - `problem`: a problem that says what happened, what it means and what
//!   to do, under a code an application declares, written as a problem
//!   document, folded where it repeats, and how often to try again;
//! - `prose`: whether a text is prose or a token, such as a URL, a path, an
//!   identifier or a pattern;
//! - `redact`: keys, shapes, a redactor, its stream and its report;
//! - `webhook`: verifying a delivery or a pushed token, checking an ID token
//!   against the rules a caller states, and accepting either once;
//! - `webhook-sign`: `webhook`, and signing a delivery as its vendor would;
//! - `webpush`: a Web Push message as the whole request a push service
//!   takes, its payload sealed and its VAPID token signed, and the push
//!   service's answer read;
//! - `statement`: detecting and reading a bank's export, and its self-check;
//! - `locale`: language tags, ranges, `Accept-Language` and spellings;
//! - `mail`: messages written as RFC 5322 writes them, an SMTP dialogue
//!   that does no I/O, and a message handed to a provider's HTTP API;
//! - `merge`: two maps merged by their keys and two texts by their lines,
//!   over what both started from, each with its conflicts named;
//! - `cloudevents`: an event as CloudEvents 1.0 writes one, read from JSON,
//!   a batch and HTTP, and written as each;
//! - `messageformat`: reading, checking and writing translated messages;
//! - `trace`: traces, metrics and logs as OpenTelemetry carries them, each
//!   text through a redactor, written as the request that sends them.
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
#[cfg(any(feature = "activitypub", feature = "token", feature = "webpush"))]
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
#[cfg(any(feature = "config", feature = "toml"))]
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
mod version;
#[cfg(feature = "webhook")]
mod webhook;
#[cfg(feature = "webpush")]
mod webpush;
#[cfg(feature = "yaml")]
mod yaml;
#[cfg(any(feature = "ical", feature = "schedule"))]
mod zone;
