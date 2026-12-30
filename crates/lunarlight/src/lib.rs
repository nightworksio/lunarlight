//! Above the layers: every Lunarlight component in one dependency, each
//! under its short name.
//!
//! The components are crates of their own, and an application can take any
//! of them alone.
//!
//! This crate is a convenience over them, not a requirement: it holds no
//! code, and re-exports each component behind a Cargo feature of the
//! component's short name, so `lunarlight::redact` is `lunarlight-redact` and
//! `lunarlight::egress_reqwest` is `lunarlight-egress-reqwest`. A component
//! is the same crate whether it is taken alone or through here.
//!
//! # A first program
//!
//! ```sh
//! cargo add lunarlight --no-default-features --features redact,secret
//! ```
//!
//! It knows a password, and takes it out of a line before the line is
//! written:
//!
//! ```
//! use lunarlight::redact::{Redactor, RuleError};
//! use lunarlight::secret::Secret;
//!
//! fn main() -> Result<(), RuleError> {
//!     let password = Secret::named("DATABASE_PASSWORD", "hunter2");
//!     let redactor = Redactor::builder()
//!         .known(vec![password])
//!         .named_known(true)
//!         .build()?;
//!
//!     // login failed for [REDACTED:DATABASE_PASSWORD]
//!     let line = redactor.text("login failed for hunter2");
//!     println!("{line}");
//! #     assert_eq!(line, "login failed for [REDACTED:DATABASE_PASSWORD]");
//!     Ok(())
//! }
//! ```
//!
//! # Everything by default, a variant on request
//!
//! Every component and every adapter is on by default. A variant names the
//! ones it wants:
//!
//! ```sh
//! cargo add lunarlight --no-default-features --features redact,webhook
//! ```
//!
//! A component comes whole, with every feature of its own but the three
//! that reach across the components (below). So `http` hands a request
//! and an answer to and from the `http` crate's, `markdown` writes HTML
//! and `webhook` signs as well as it verifies.
//!
//! A feature per layer turns on that layer's components: `base`, `values`,
//! `engines`, `edges` and `proof`. The layers below come in only as those
//! components name them, so `engines` compiles the values an engine reads
//! with and no other. A layer's feature takes its core crates and its
//! backends, and none of its runtime adapters, so each builds for
//! `wasm32-unknown-unknown` and `wasm32-wasip2`.
//!
//! # Adapters
//!
//! An adapter is a feature like a component. `crypto-native`,
//! `egress-reqwest`, `egress-tokio`, `trace-grpc`, `mcp-tokio`,
//! `store-postgres` and `store-sqlite` reach a runtime or a C library that
//! no wasm32 target has, so they are compiled off wasm32 alone and the
//! default builds on every target.
//!
//! The adapters of Workers and of Spin are empty off their host.
//!
//! `lunarlight-egress-fastly` and `lunarlight-store-fastly-kv` are each a
//! workspace of its own and are taken alone, and `lunarlight-testkit` is
//! only ever a dev-dependency, so none of them is here. Nor are the host
//! crates `native`, `stop-tokio` and `open`, which carry out no component's
//! port: the adapters that need one name it.
//!
//! # Across the components
//!
//! - `problem` turns on `lunarlight-problem`, and the conversion of the
//!   errors of every other component that is on into a `Problem`.
//! - `js`, which is off by default, turns on the `js` feature of each
//!   component that has one, for a JavaScript host on
//!   `wasm32-unknown-unknown`.
//! - `system`, which is off by default, turns on the `system` feature of
//!   each component that has one: the host's own source behind a port,
//!   such as `rand`'s `SystemRandom`, which an application names and a
//!   component does not.

#![forbid(unsafe_code)]

#[cfg(feature = "backoff")]
pub use lunarlight_backoff as backoff;

#[cfg(feature = "bytes")]
pub use lunarlight_bytes as bytes;

#[cfg(feature = "calendar")]
pub use lunarlight_calendar as calendar;

#[cfg(feature = "cbor")]
pub use lunarlight_cbor as cbor;

#[cfg(feature = "clock")]
pub use lunarlight_clock as clock;

#[cfg(feature = "encoding")]
pub use lunarlight_encoding as encoding;

#[cfg(feature = "forges")]
pub use lunarlight_forges as forges;

#[cfg(feature = "glob")]
pub use lunarlight_glob as glob;

#[cfg(feature = "idna")]
pub use lunarlight_idna as idna;

#[cfg(feature = "ip")]
pub use lunarlight_ip as ip;

#[cfg(feature = "lines")]
pub use lunarlight_lines as lines;

#[cfg(feature = "lock")]
pub use lunarlight_lock as lock;

#[cfg(feature = "named")]
pub use lunarlight_named as named;

#[cfg(feature = "number")]
pub use lunarlight_number as number;

#[cfg(feature = "places")]
pub use lunarlight_places as places;

#[cfg(feature = "port")]
pub use lunarlight_port as port;

#[cfg(feature = "rand")]
pub use lunarlight_rand as rand;

#[cfg(feature = "said")]
pub use lunarlight_said as said;

#[cfg(feature = "secret")]
pub use lunarlight_secret as secret;

#[cfg(feature = "shown")]
pub use lunarlight_shown as shown;

#[cfg(feature = "textmark")]
pub use lunarlight_textmark as textmark;

#[cfg(feature = "unicode")]
pub use lunarlight_unicode as unicode;

#[cfg(feature = "units")]
pub use lunarlight_units as units;

#[cfg(feature = "withheld")]
pub use lunarlight_withheld as withheld;

#[cfg(feature = "cloudevents")]
pub use lunarlight_cloudevents as cloudevents;

#[cfg(feature = "codegen")]
pub use lunarlight_codegen as codegen;

#[cfg(feature = "crypto")]
pub use lunarlight_crypto as crypto;

#[cfg(feature = "csv")]
pub use lunarlight_csv as csv;

#[cfg(feature = "directive")]
pub use lunarlight_directive as directive;

#[cfg(feature = "exposition")]
pub use lunarlight_exposition as exposition;

#[cfg(feature = "gitconfig")]
pub use lunarlight_gitconfig as gitconfig;

#[cfg(feature = "gzip")]
pub use lunarlight_gzip as gzip;

#[cfg(feature = "http")]
pub use lunarlight_http as http;

#[cfg(feature = "ident")]
pub use lunarlight_ident as ident;

#[cfg(feature = "json")]
pub use lunarlight_json as json;

#[cfg(feature = "locale")]
pub use lunarlight_locale as locale;

#[cfg(feature = "log")]
pub use lunarlight_log as log;

#[cfg(feature = "merge")]
pub use lunarlight_merge as merge;

#[cfg(feature = "problem")]
pub use lunarlight_problem as problem;

#[cfg(feature = "promql")]
pub use lunarlight_promql as promql;

#[cfg(feature = "prose")]
pub use lunarlight_prose as prose;

#[cfg(feature = "re2")]
pub use lunarlight_re2 as re2;

#[cfg(feature = "schedule")]
pub use lunarlight_schedule as schedule;

#[cfg(feature = "schema")]
pub use lunarlight_schema as schema;

#[cfg(feature = "settings")]
pub use lunarlight_settings as settings;

#[cfg(feature = "socket")]
pub use lunarlight_socket as socket;

#[cfg(feature = "sse")]
pub use lunarlight_sse as sse;

#[cfg(feature = "tar")]
pub use lunarlight_tar as tar;

#[cfg(feature = "toml")]
pub use lunarlight_toml as toml;

#[cfg(feature = "trace")]
pub use lunarlight_trace as trace;

#[cfg(feature = "typed")]
pub use lunarlight_typed as typed;

#[cfg(feature = "url")]
pub use lunarlight_url as url;

#[cfg(feature = "vendors")]
pub use lunarlight_vendors as vendors;

#[cfg(feature = "version")]
pub use lunarlight_version as version;

#[cfg(feature = "wrangler")]
pub use lunarlight_wrangler as wrangler;

#[cfg(feature = "xml")]
pub use lunarlight_xml as xml;

#[cfg(feature = "yaml")]
pub use lunarlight_yaml as yaml;

#[cfg(feature = "activitypub")]
pub use lunarlight_activitypub as activitypub;

#[cfg(feature = "aws")]
pub use lunarlight_aws as aws;

#[cfg(feature = "browser")]
pub use lunarlight_browser as browser;

#[cfg(feature = "catalog")]
pub use lunarlight_catalog as catalog;

#[cfg(feature = "chat")]
pub use lunarlight_chat as chat;

#[cfg(feature = "ci")]
pub use lunarlight_ci as ci;

#[cfg(feature = "client")]
pub use lunarlight_client as client;

#[cfg(feature = "codeowners")]
pub use lunarlight_codeowners as codeowners;

#[cfg(feature = "config")]
pub use lunarlight_config as config;

#[cfg(feature = "contract")]
pub use lunarlight_contract as contract;

#[cfg(feature = "crawl")]
pub use lunarlight_crawl as crawl;

#[cfg(feature = "facts")]
pub use lunarlight_facts as facts;

#[cfg(feature = "feed")]
pub use lunarlight_feed as feed;

#[cfg(feature = "forge")]
pub use lunarlight_forge as forge;

#[cfg(feature = "gateway")]
pub use lunarlight_gateway as gateway;

#[cfg(feature = "hls")]
pub use lunarlight_hls as hls;

#[cfg(feature = "ical")]
pub use lunarlight_ical as ical;

#[cfg(feature = "jsonld")]
pub use lunarlight_jsonld as jsonld;

#[cfg(feature = "llm")]
pub use lunarlight_llm as llm;

#[cfg(feature = "mail")]
pub use lunarlight_mail as mail;

#[cfg(feature = "markdown")]
pub use lunarlight_markdown as markdown;

#[cfg(feature = "mcp")]
pub use lunarlight_mcp as mcp;

#[cfg(feature = "messageformat")]
pub use lunarlight_messageformat as messageformat;

#[cfg(feature = "oauth")]
pub use lunarlight_oauth as oauth;

#[cfg(feature = "oci")]
pub use lunarlight_oci as oci;

#[cfg(feature = "openid")]
pub use lunarlight_openid as openid;

#[cfg(feature = "parts")]
pub use lunarlight_parts as parts;

#[cfg(feature = "redact")]
pub use lunarlight_redact as redact;

#[cfg(feature = "registry")]
pub use lunarlight_registry as registry;

#[cfg(feature = "session")]
pub use lunarlight_session as session;

#[cfg(feature = "shortcuts")]
pub use lunarlight_shortcuts as shortcuts;

#[cfg(feature = "signature")]
pub use lunarlight_signature as signature;

#[cfg(feature = "sigstore")]
pub use lunarlight_sigstore as sigstore;

#[cfg(feature = "slack")]
pub use lunarlight_slack as slack;

#[cfg(feature = "spa")]
pub use lunarlight_spa as spa;

#[cfg(feature = "statement")]
pub use lunarlight_statement as statement;

#[cfg(feature = "token")]
pub use lunarlight_token as token;

#[cfg(feature = "translate")]
pub use lunarlight_translate as translate;

#[cfg(feature = "webauthn")]
pub use lunarlight_webauthn as webauthn;

#[cfg(feature = "webhook")]
pub use lunarlight_webhook as webhook;

#[cfg(feature = "webpush")]
pub use lunarlight_webpush as webpush;

#[cfg(feature = "audit")]
pub use lunarlight_audit as audit;

#[cfg(feature = "cache")]
pub use lunarlight_cache as cache;

#[cfg(feature = "claim")]
pub use lunarlight_claim as claim;

#[cfg(feature = "daemon")]
pub use lunarlight_daemon as daemon;

#[cfg(feature = "egress")]
pub use lunarlight_egress as egress;

#[cfg(feature = "files")]
pub use lunarlight_files as files;

#[cfg(feature = "ledger")]
pub use lunarlight_ledger as ledger;

#[cfg(feature = "pace")]
pub use lunarlight_pace as pace;

#[cfg(feature = "queue")]
pub use lunarlight_queue as queue;

#[cfg(feature = "sql")]
pub use lunarlight_sql as sql;

#[cfg(feature = "workflow")]
pub use lunarlight_workflow as workflow;

#[cfg(feature = "mailer")]
pub use lunarlight_mailer as mailer;

#[cfg(feature = "signin")]
pub use lunarlight_signin as signin;

#[cfg(feature = "signin-mailer")]
pub use lunarlight_signin_mailer as signin_mailer;

#[cfg(feature = "tuf")]
pub use lunarlight_tuf as tuf;

#[cfg(feature = "webhook-sender")]
pub use lunarlight_webhook_sender as webhook_sender;

#[cfg(feature = "store")]
pub use lunarlight_store as store;

#[cfg(feature = "cassette")]
pub use lunarlight_cassette as cassette;

#[cfg(feature = "doctor")]
pub use lunarlight_doctor as doctor;

#[cfg(feature = "crypto-rustcrypto")]
pub use lunarlight_crypto_rustcrypto as crypto_rustcrypto;

#[cfg(all(feature = "crypto-native", not(target_family = "wasm")))]
pub use lunarlight_crypto_native as crypto_native;

#[cfg(feature = "crypto-webcrypto")]
pub use lunarlight_crypto_webcrypto as crypto_webcrypto;

#[cfg(feature = "aws-lambda")]
pub use lunarlight_aws_lambda as aws_lambda;

#[cfg(feature = "llm-workers")]
pub use lunarlight_llm_workers as llm_workers;

#[cfg(feature = "llm-spin")]
pub use lunarlight_llm_spin as llm_spin;

#[cfg(feature = "dom")]
pub use lunarlight_dom as dom;

#[cfg(feature = "leptos")]
pub use lunarlight_leptos as leptos;

#[cfg(all(feature = "egress-reqwest", not(target_family = "wasm")))]
pub use lunarlight_egress_reqwest as egress_reqwest;

#[cfg(all(feature = "egress-tokio", not(target_family = "wasm")))]
pub use lunarlight_egress_tokio as egress_tokio;

#[cfg(all(feature = "trace-grpc", not(target_family = "wasm")))]
pub use lunarlight_trace_grpc as trace_grpc;

#[cfg(all(feature = "mcp-tokio", not(target_family = "wasm")))]
pub use lunarlight_mcp_tokio as mcp_tokio;

#[cfg(feature = "egress-fetch")]
pub use lunarlight_egress_fetch as egress_fetch;

#[cfg(feature = "egress-wasi")]
pub use lunarlight_egress_wasi as egress_wasi;

#[cfg(feature = "egress-workers")]
pub use lunarlight_egress_workers as egress_workers;

#[cfg(feature = "store-js")]
pub use lunarlight_store_js as store_js;

#[cfg(feature = "store-postgres-dialect")]
pub use lunarlight_store_postgres_dialect as store_postgres_dialect;

#[cfg(feature = "store-sqlite-dialect")]
pub use lunarlight_store_sqlite_dialect as store_sqlite_dialect;

#[cfg(feature = "store-d1")]
pub use lunarlight_store_d1 as store_d1;

#[cfg(feature = "store-deno-kv")]
pub use lunarlight_store_deno_kv as store_deno_kv;

#[cfg(feature = "store-durable-object")]
pub use lunarlight_store_durable_object as store_durable_object;

#[cfg(feature = "store-dynamodb")]
pub use lunarlight_store_dynamodb as store_dynamodb;

#[cfg(feature = "store-forge")]
pub use lunarlight_store_forge as store_forge;

#[cfg(all(feature = "store-postgres", not(target_family = "wasm")))]
pub use lunarlight_store_postgres as store_postgres;

#[cfg(feature = "store-spin")]
pub use lunarlight_store_spin as store_spin;

#[cfg(all(feature = "store-sqlite", not(target_family = "wasm")))]
pub use lunarlight_store_sqlite as store_sqlite;

#[cfg(feature = "files-std")]
pub use lunarlight_files_std as files_std;

#[cfg(feature = "files-s3")]
pub use lunarlight_files_s3 as files_s3;

#[cfg(feature = "files-r2")]
pub use lunarlight_files_r2 as files_r2;

#[cfg(feature = "files-forge")]
pub use lunarlight_files_forge as files_forge;

#[cfg(feature = "claim-std")]
pub use lunarlight_claim_std as claim_std;

#[cfg(feature = "daemon-std")]
pub use lunarlight_daemon_std as daemon_std;
