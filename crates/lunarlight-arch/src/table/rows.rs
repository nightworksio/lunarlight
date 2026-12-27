//! The rows of [`super::COMPONENTS`], one for every crate, kept apart from
//! the lists the rules read beside them.

use super::{
    BRIDGE, CASSETTE, Component, Layer, PORT, PROBLEM, STORE_JS, STORE_POSTGRES_DIALECT,
    STORE_SQLITE_DIALECT, TESTKIT, UMBRELLA, adapter, ambient, at, core, harness, lifted,
};
use crate::layout::{Bans, Readme, Role, Row};

/// Every crate of the root workspace and of each of [`super::WORKSPACES`].
/// A crate that is not listed here fails the placement rule, and so does a
/// row whose crate no longer exists.
///
/// A row's rank is the one its crate's dependencies give it: 0 where it
/// names no crate of its own layer, which is what a row that writes no
/// rank says, and else one above the highest rank it names there.
pub(super) const ROWS: &[Component] = &[
    // The environment-backed `Secrets` reads the environment and the files
    // it names. Its port is written by `port`, the hosts a secret is bound
    // to are read by `idna`'s grammar of a host's name and `ip`'s reading
    // of an address, and a word is read by `unicode`'s classes. `idna` is
    // a rank above `unicode`, so `secret` stands a rank above `idna`.
    Component {
        rank: 2,
        ..ambient(
            "lunarlight-secret",
            Layer::Base,
            &["std::env::vars_os", "std::fs::read_to_string"],
        )
    },
    // The system clock reads the host's time. Its ports are written by
    // `port` in the same way.
    Component {
        rank: 1,
        ..ambient(
            "lunarlight-clock",
            Layer::Base,
            &["std::time::SystemTime::now"],
        )
    },
    // The system source of random bytes asks the host through getrandom,
    // which the workspace's file does not ban. Its port is written by
    // `port` in the same way.
    at(1, core("lunarlight-rand", Layer::Base)),
    // A text's lines and places, and why a reader refused one, which it says
    // through `said`, a rank below it.
    at(1, core("lunarlight-lines", Layer::Base)),
    core("lunarlight-glob", Layer::Base),
    // Text from elsewhere, written so that a terminal or a log shows what it
    // is. Its lines end where `lines` ends them, a rank below it, and its
    // columns are `unicode`'s.
    at(2, core("lunarlight-shown", Layer::Base)),
    // How long to wait before trying again, and the share of a wait a draw
    // moves it by. It names nothing: the caller brings the draw.
    core("lunarlight-backoff", Layer::Base),
    // A closed set of values, each written as one name and found again by
    // it, through one declarative macro, and a name split into its words
    // and written in a case. It names nothing.
    core("lunarlight-named", Layer::Base),
    // Addresses and the ranges they are listed in, read and written one
    // way, and IANA's special-purpose blocks. It names nothing.
    core("lunarlight-ip", Layer::Base),
    // CBOR read within bounds in CTAP2's canonical form, for the keys and
    // attestations of passkeys. It names nothing.
    core("lunarlight-cbor", Layer::Base),
    // Sizes in bytes, read and written in decimal and binary units, each
    // by its own symbol. Its units are found by their symbols through
    // `named`, a rank below it.
    at(1, core("lunarlight-units", Layer::Base)),
    // The plumbing every port has: the boxed future, the twin and the
    // forwards, written by one declarative macro. It names nothing, so the
    // ports of its own layer are written with it.
    core(PORT, Layer::Base),
    // The bytes of a binary structure read from the front, big-endian,
    // which `webauthn`, `crypto-rustcrypto` and `socket` read with. It names
    // nothing.
    core("lunarlight-bytes", Layer::Base),
    // The proleptic Gregorian calendar as numbers, a date as the days from
    // 1970 and the days of a month, which `ident` and `ical` count dates
    // with. It names nothing.
    core("lunarlight-calendar", Layer::Base),
    // A domain name in any script, as IDNA2008 and UTS #46 read it, with
    // Punycode and Normalization Form C, which `schema` and `url` both read
    // names by. It reads each character by `unicode`'s tables, a rank
    // below it.
    at(1, core("lunarlight-idna", Layer::Base)),
    // What Unicode says of a character, from one set of tables at one
    // version: the combining marks, the characters of a word, the small
    // letters, the properties IDNA reads and UTS #46's mapping, which `idna`,
    // `secret`, `codegen`, `locale` and `prose` read characters by. It names
    // nothing.
    core("lunarlight-unicode", Layer::Base),
    // Bytes written as text and read back, in base64, in hexadecimal and in
    // percent-encoding, which every component that writes or reads a key,
    // a digest, a body or a part of a URL does through. It names nothing.
    core("lunarlight-encoding", Layer::Base),
    // A lock whose wait is a future over the standard library's wakers,
    // fair and safe to cancel, and one lock for each key, which a host
    // with one thread and no runtime holds its work apart by. It names
    // nothing.
    core("lunarlight-lock", Layer::Base),
    // The places each client of a process may hold at a time, which every
    // server that clients reach with no proxy in front bounds. It counts a
    // client by `ip`'s ranges, a rank below it.
    at(1, core("lunarlight-places", Layer::Base)),
    // What was said to a person: a message's id, its arguments and its
    // English, which the error of every layer says itself through. It
    // names nothing.
    core("lunarlight-said", Layer::Base),
    // `http` converts its error into a `Problem` behind its `problem`
    // feature: `problem` names no crate of the layer, and every crate that
    // converts an error stands a rank above it.
    at(1, core("lunarlight-http", Layer::Values)),
    // The ports a connection is made through. A connection fails as a
    // request goes unanswered, to a host as a request's is named, and a
    // WebSocket opens with a request's headers, so it names `http`, a rank
    // below it. It converts its error behind the same feature.
    at(2, core("lunarlight-socket", Layer::Values)),
    core(PROBLEM, Layer::Values),
    // `locale` converts its error in the same way, behind the same
    // feature.
    at(1, core("lunarlight-locale", Layer::Values)),
    // `xml` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-xml", Layer::Values)),
    // `ident` converts its error in the same way, behind the same
    // feature, and names `calendar`, in the layer below, whose month
    // lengths a date it reads is held to.
    at(1, core("lunarlight-ident", Layer::Values)),
    // `gitconfig` converts its error in the same way, behind the same
    // feature, and names nothing else.
    at(1, core("lunarlight-gitconfig", Layer::Values)),
    // A regular expression in RE2's syntax, as Go's programs take one,
    // written as the Rust expression that matches the same text. It
    // converts its error in the same way, behind the same feature, and
    // names nothing else.
    at(1, core("lunarlight-re2", Layer::Values)),
    // `tar` converts its error in the same way, behind the same feature,
    // and holds a path to the rule of `glob`, below it.
    at(1, core("lunarlight-tar", Layer::Values)),
    // `gzip` converts its error in the same way, behind the same feature,
    // and names nothing else.
    at(1, core("lunarlight-gzip", Layer::Values)),
    // `csv` converts its error in the same way, behind the same feature,
    // and reads its bytes through `lines`, below it.
    at(1, core("lunarlight-csv", Layer::Values)),
    // Two maps merged by their keys and two texts by their lines, over what
    // both started from. A text is cut into its lines by `lines`, in the
    // layer below. It converts its error behind the same feature, and
    // names nothing else.
    at(1, core("lunarlight-merge", Layer::Values)),
    // A URL read as the WHATWG URL Standard reads one, its host through
    // `idna`, in the layer below, and its login held as `secret` holds a
    // credential. It converts its error behind the same feature, and names
    // nothing else.
    at(1, core("lunarlight-url", Layer::Values)),
    // An application's settings, read once into its own type through
    // `secret`'s port, with the name that was meant for a missing one found
    // by `named`, both in the layer below. It converts its error behind the
    // same feature, and names nothing else.
    at(1, core("lunarlight-settings", Layer::Values)),
    // A tool's directives in comments, read and resolved to the lines each
    // covers. It names nothing.
    core("lunarlight-directive", Layer::Values),
    // `json` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-json", Layer::Values)),
    // `yaml` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-yaml", Layer::Values)),
    // A TOML file read and edited in place, and its string writer.
    // `toml` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-toml", Layer::Values)),
    Component {
        // `crypto` converts its errors in the same way, behind the same
        // feature. Its vectors are answered through its pure-Rust adapter,
        // a rank above it, which only its tests can name: the adapter is
        // built on `crypto`, and cargo takes that circle from a
        // dev-dependency alone. It is the one sibling a row lists.
        rank: 1,
        siblings: &["lunarlight-crypto-rustcrypto"],
        ..core("lunarlight-crypto", Layer::Values)
    },
    // Server-Sent Events, read, written and resumed. It converts its error
    // behind the same feature, and a reconnection sends its last event id
    // in a request's header, held to `http`'s rule of one, a rank below
    // it.
    at(2, core("lunarlight-sse", Layer::Values)),
    // Versions of four schemes, read and ordered. It names `problem`,
    // behind the same feature, and `glob`, in the layer below, which a
    // bump pattern is matched by.
    at(1, core("lunarlight-version", Layer::Values)),
    // Cron expressions and quiet hours on a zone's wall clock, over `jiff`
    // and `clock`'s port. It names nothing else but `problem`, behind the
    // same feature.
    at(1, core("lunarlight-schedule", Layer::Values)),
    // What a code generator writes for each language: names, string
    // literals, lines with doc comments, and a client's types from a
    // schema's model. It names `named` and `shown`, in the layer below, for
    // a language found by its name, a name's words and casings, and the
    // characters it escapes, converts
    // its error behind the same feature, and reads the model of `schema`, a
    // rank below it.
    at(3, core("lunarlight-codegen", Layer::Values)),
    // An event as CloudEvents 1.0 writes one, in JSON and over HTTP. It
    // converts its error behind the same feature, reads its document
    // through `json` and its message's headers through `http`, holds a URI
    // and a moment to the formats of `schema`, and carries a span's context
    // as `trace` writes one, a rank below it.
    at(4, core("lunarlight-cloudevents", Layer::Values)),
    // JSON Schema: a document checked against a schema, the schema read
    // into a model of types, and two models compared. It converts its error
    // behind the same feature, reads every document through `json`, and
    // resolves a `$ref` and reads its fragment as `http` resolves a
    // reference and reads a percent-escape, each a rank below it.
    at(2, core("lunarlight-schema", Layer::Values)),
    // Metrics in the text formats Prometheus scrapes, read and written. It
    // tells a format by its media type as `http` reads one, and writes a
    // number as `json` does, each a rank below it, reads through `lines`,
    // below the layer, and converts its errors behind the same feature.
    at(2, core("lunarlight-exposition", Layer::Values)),
    // Traces, metrics and logs as OpenTelemetry carries them, each
    // attribute through a redactor it names by a trait of its own, so that
    // `redact`, above it, is one. It converts its errors behind the same
    // feature; an export is a request of `http`'s, sent through its port,
    // and a trace is read from a request's headers and carried on in them;
    // it quotes a string and writes a double as `json` does; and
    // Prometheus' text is written by `exposition`, a rank below it.
    at(3, core("lunarlight-trace", Layer::Values)),
    // Signing, verifying and sealing in pure Rust. The libraries it does
    // them with stay out of `crypto`, and out of the list of what a core
    // crate of the layer may name. It needs no runtime and no C compiler,
    // so it builds for both wasm32 targets, beneath every core crate that
    // names it. It stands a rank above `crypto`, which it adapts.
    at(
        2,
        Row::new(
            "lunarlight-crypto-rustcrypto",
            Layer::Values,
            Role::Adapter {
                of: "lunarlight-crypto",
            },
        ),
    ),
    // Signing, verifying and sealing with ring or aws-lc-rs, for a native
    // process, and with ring for a WASI one. AWS-LC builds for no wasm32
    // target, so it is no core crate; wasm.sh builds its `Ring` for both of
    // WASI's targets. What neither library carries out it hands to
    // `crypto-rustcrypto`, a rank below it.
    at(
        3,
        Row::new(
            "lunarlight-crypto-native",
            Layer::Values,
            Role::Adapter {
                of: "lunarlight-crypto",
            },
        ),
    ),
    // Signing, verifying, sealing and agreeing secrets with the host's
    // WebCrypto, through `js-sys`, `wasm-bindgen` and its futures, and
    // `send_wrapper`'s claim that a promise is awaited on the thread it was
    // made on. What WebCrypto does not carry out it hands to
    // `crypto-rustcrypto`, a rank below it.
    at(
        3,
        Row::new(
            "lunarlight-crypto-webcrypto",
            Layer::Values,
            Role::Adapter {
                of: "lunarlight-crypto",
            },
        ),
    ),
    // What Slack's Web API means by the error codes it answers with, which
    // `gateway` and `chat` both read from a rank above it. It names
    // nothing.
    core("lunarlight-slack", Layer::Engines),
    core("lunarlight-redact", Layer::Engines),
    core("lunarlight-webhook", Layer::Engines),
    core("lunarlight-statement", Layer::Engines),
    core("lunarlight-messageformat", Layer::Engines),
    // A crate's messages, each one of `messageformat`'s, in a file for each
    // language: read, checked, and written as code over `said`.
    at(1, core("lunarlight-catalog", Layer::Engines)),
    core("lunarlight-facts", Layer::Engines),
    core("lunarlight-markdown", Layer::Engines),
    // Whether a text is prose or a token: a URL as `url` reads one, in the
    // layer below, and a name's words as `named` finds them and a letter as
    // `unicode` says it, both in the base layer.
    core("lunarlight-prose", Layer::Engines),
    // AWS's signatures and endpoints, over `http`'s request.
    core("lunarlight-aws", Layer::Engines),
    // A function run under Lambda's runtime API over any `Http`, each HTTP
    // request read as `aws`'s payload. It reaches nothing the workspace
    // bans, so the bans hold it as they hold a core crate. It stands a
    // rank above `aws`, which it adapts.
    Component {
        rank: 1,
        bans: Bans::Workspace,
        outside: Some(&["jiff"]),
        ..adapter("lunarlight-aws-lambda", Layer::Engines, "lunarlight-aws")
    },
    core("lunarlight-feed", Layer::Engines),
    // Signatures that travel with a message, over `http`'s structured
    // fields and `json`'s canonical form.
    core("lunarlight-signature", Layer::Engines),
    // OAuth 2.0 token requests and their answers, over `http`'s request
    // and response and `crypto`'s signer.
    core("lunarlight-oauth", Layer::Engines),
    // A CODEOWNERS file as each forge reads it, over `glob` and `re2`.
    core("lunarlight-codeowners", Layer::Engines),
    // HLS playlists read, their addresses resolved and rewritten, over
    // `lines` and `secret`.
    core("lunarlight-hls", Layer::Engines),
    // Which CI a job runs in, and what it writes to the CI's log, with
    // the repository of a Jenkins job read from its remote by `gitconfig`.
    core("lunarlight-ci", Layer::Engines),
    // The OCI Distribution API as requests and answers, over `http`'s
    // request and challenges, with a tag read by `version`.
    core("lunarlight-oci", Layer::Engines),
    // Sigstore's bundles and cosign's signatures verified, over `crypto`'s
    // certificates, with an identity held to by `glob` and JSON read by
    // `json`.
    core("lunarlight-sigstore", Layer::Engines),
    // Mail as values: messages written as RFC 5322 writes them, and an
    // SMTP dialogue that sends and reads bytes it is handed.
    core("lunarlight-mail", Layer::Engines),
    // Discord's Gateway and Slack's Socket Mode as sessions that do no I/O,
    // over `http`'s request and response and `json`'s reader, with
    // Slack's error codes read as `slack`, a rank below it, reads them.
    at(1, core("lunarlight-gateway", Layer::Engines)),
    // GitHub's, GitLab's and Forgejo's REST APIs as requests and answers,
    // over `http`'s request, response and links.
    core("lunarlight-forge", Layer::Engines),
    // Files other programs own, edited a value at a time: `.env` and INI
    // files, regions and a marker of whose a file is, and a value at a
    // dotted path in YAML through `yaml`'s edits, in TOML through `toml`'s,
    // in JSON through `json`'s and in XML at the places `xml` reads.
    core("lunarlight-config", Layer::Engines),
    // Requests to language models that answer within a JSON schema, and
    // their answers read, over `http`'s request and response, `json`'s
    // bounded reader and `secret`'s keys.
    core("lunarlight-llm", Layer::Engines),
    // `llm`'s port over the models Workers AI runs, through a Worker's
    // binding. An adapter stands a rank above what it adapts.
    at(
        1,
        adapter("lunarlight-llm-workers", Layer::Engines, "lunarlight-llm"),
    ),
    // `llm`'s port over the models Spin runs, through its `llm` interface.
    at(
        1,
        adapter("lunarlight-llm-spin", Layer::Engines, "lunarlight-llm"),
    ),
    // Short signed tokens for a purpose, with an expiry, signed and checked
    // through `crypto`'s ports, with a nonce from `rand`, a time from
    // `clock`, and the token held as `secret`'s secret.
    core("lunarlight-token", Layer::Engines),
    // A Web Push message as the whole request a push service takes, and
    // its answer read, over `http`'s request and response and `crypto`'s
    // VAPID token and push sealer.
    core("lunarlight-webpush", Layer::Engines),
    // iCalendar files read within bounds and written, their events placed
    // by `jiff`'s days, wall clocks and moments, and their recurrences
    // expanded over `schedule`'s zones.
    core("lunarlight-ical", Layer::Engines),
    // Passkeys on the server: a registration and an authentication checked,
    // the attestation object and the authenticator data read with `cbor`,
    // the key read and its signatures checked through `crypto`, and the
    // challenge drawn through `rand`.
    core("lunarlight-webauthn", Layer::Engines),
    // A cookie session's core, with no store and no cookie: its id drawn
    // through `rand` and kept under `crypto`'s SHA-256, its limits counted
    // by `clock`'s seconds, and the check that a request came from the
    // application's own pages, its origins read as `http` reads one.
    core("lunarlight-session", Layer::Engines),
    // Package registries as requests and answers, over `http`'s request
    // and response, `json`'s strict reader, `xml`'s HTML and `version`'s
    // schemes.
    core("lunarlight-registry", Layer::Engines),
    // A site's robots.txt read as RFC 9309 reads it, within a bound of
    // work, and its sitemaps read through `xml` and written.
    core("lunarlight-crawl", Layer::Engines),
    // The JSON-LD in a web page, found through `xml`'s HTML reader as a
    // browser finds it, each block read by `json`'s reader and each
    // duration's parts by `units`' decimal lengths of time.
    core("lunarlight-jsonld", Layer::Engines),
    // A machine translation service's request written and its answer read,
    // over `http`'s request and response, each language named by `locale`'s
    // tags and each answer read by `json`'s bounded reader.
    core("lunarlight-translate", Layer::Engines),
    // A Model Context Protocol server as a state machine: each message read
    // and each reply written through `json`'s JSON-RPC, a tool's arguments
    // held to its schema by `schema`, a request over HTTP judged by `http`'s
    // headers and each event of a stream written by `sse`.
    core("lunarlight-mcp", Layer::Engines),
    // A browser driven over the DevTools Protocol or WebDriver BiDi as
    // state machines, and screenshots of a page's marked elements: each
    // frame read by `json`'s reader, each capture by `encoding`'s base64,
    // each address as `url` reads one, and a run carried over `socket`'s
    // WebSocket by `clock`'s time.
    core("lunarlight-browser", Layer::Engines),
    // A built single-page app served from memory: its page read by `xml`'s
    // HTML reader, its policy, its ranges and its conditions `http`'s, and
    // its tags `crypto`'s SHA-256.
    core("lunarlight-spa", Layer::Engines),
    // What an application's page asks its own API: its questions over
    // `http`'s port and its problems read back.
    core("lunarlight-client", Layer::Engines),
    // An application's keyboard shortcuts: a modifier found by its name
    // through `named`, in the base layer, and nothing else.
    core("lunarlight-shortcuts", Layer::Engines),
    // The behaviour of a page's parts: a list, a dialog, tabs, a notice, a
    // field. Its closed sets are found by their names through `named`, the
    // way a text runs is `locale`'s, and it names nothing else.
    core("lunarlight-parts", Layer::Engines),
    // The page of a browser, read and told through `web-sys`: an adapter
    // that names no framework, so that one of any framework is written over
    // it. It keeps the workspace's bans.
    at(
        1,
        Row::new(
            "lunarlight-dom",
            Layer::Engines,
            Role::Adapter {
                of: "lunarlight-shortcuts",
            },
        ),
    ),
    // The page joined to Leptos, over `dom`: how long a listener, a scope
    // and a wait live. It names the framework's signals and not the
    // framework.
    at(
        2,
        Row::new(
            "lunarlight-leptos",
            Layer::Engines,
            Role::Adapter {
                of: "lunarlight-dom",
            },
        ),
    ),
    // PromQL over samples a port hands in: a number and a scrape are
    // `exposition`'s, a matcher's expression `re2`'s, and a request's form
    // `http`'s.
    core("lunarlight-promql", Layer::Engines),
    // ActivityPub's documents, inbox checks and deliveries, over
    // `signature`'s `cavage`, a rank below it.
    at(1, core("lunarlight-activitypub", Layer::Engines)),
    // A post to a chat, written in its vendor's markup through `markdown`'s
    // chat profiles. It names `oauth`, `webhook` and `slack` of its layer
    // too, and `gateway`, which is a rank above them, so it stands a rank
    // above `gateway`.
    at(2, core("lunarlight-chat", Layer::Engines)),
    core("lunarlight-egress", Layer::Edges),
    // An adapter stands a rank above what it adapts. Its TLS and its
    // resolver are `native`'s, which every native adapter shares, and
    // which is itself a rank above `egress`.
    at(
        2,
        adapter(
            "lunarlight-egress-reqwest",
            Layer::Edges,
            "lunarlight-egress",
        ),
    ),
    // Connections held to the policy, over tokio. Its TLS and its resolver
    // are `native`'s, as `egress-reqwest`'s are.
    at(
        2,
        adapter("lunarlight-egress-tokio", Layer::Edges, "lunarlight-egress"),
    ),
    at(
        1,
        adapter("lunarlight-egress-fetch", Layer::Edges, "lunarlight-egress"),
    ),
    at(
        1,
        adapter("lunarlight-egress-spin", Layer::Edges, "lunarlight-egress"),
    ),
    // Connections held to the policy in a Worker, over its sockets and the
    // WebSocket its `fetch` opens.
    at(
        1,
        adapter(
            "lunarlight-egress-workers",
            Layer::Edges,
            "lunarlight-egress",
        ),
    ),
    // A workspace of its own, `standalone/lunarlight-egress-fastly`:
    // Fastly's library brings second versions of crates the root's lockfile
    // holds one of. It reads a request's URL with `url`, whose `Url` is
    // the one Fastly's library takes.
    Component {
        rank: 1,
        outside: Some(&["fastly", "url"]),
        ..adapter(
            "lunarlight-egress-fastly",
            Layer::Edges,
            "lunarlight-egress",
        )
    },
    // OTLP over gRPC for a native process: a client of `http`'s port in
    // HTTP/2, over tokio, that hands an answer's trailers back, through
    // which `trace` sends what it writes for gRPC. It names no crate it
    // adapts: `trace` sends through the port and is not named. Its TLS is
    // `native`'s, which every native adapter shares, a rank below it.
    at(
        2,
        Row::new("lunarlight-trace-grpc", Layer::Edges, Role::Host),
    ),
    // What the native adapters share, so it is written once: the TLS a
    // client speaks and the system resolver. It adapts no one component,
    // and behind its `policy` feature it reads `egress`'s policy and its
    // resolver is `egress`'s `Resolver`, a rank below it.
    at(1, Row::new("lunarlight-native", Layer::Edges, Role::Host)),
    // The signals a process is told to stop by, waited for on tokio. They are
    // the operating system's, so it is a host's and no core crate's, and it
    // adapts no component. Whatever serves on tokio waits for them by it.
    Row::new("lunarlight-stop-tokio", Layer::Edges, Role::Host),
    // A program that is a server of the Model Context Protocol: `mcp`'s
    // session, in a layer below, served on the program's own streams until
    // `stop-tokio`, a rank below, says to stop. It takes the streams for
    // itself, so it is a host's and no core crate's.
    Component {
        rank: 1,
        bans: Bans::Own,
        ..Row::new("lunarlight-mcp-tokio", Layer::Edges, Role::Host)
    },
    // A page of this machine's own opened in the person's browser by the
    // platform's opener. It starts a process, so it is a host's and no core
    // crate's, and adapts no component: it reads the page's address by
    // `url`, in a layer below.
    Component {
        bans: Bans::Own,
        ..Row::new("lunarlight-open", Layer::Edges, Role::Host)
    },
    core("lunarlight-pace", Layer::Edges),
    core("lunarlight-store", Layer::Edges),
    // A value kept for a time over any store: it keeps its entries through
    // `store`'s `Kv` and takes turns by its lease, a rank below it.
    at(1, core("lunarlight-cache", Layer::Edges)),
    // What the backends behind a JavaScript binding share, out of the port
    // crate so that a change to it is no change to the ports. It reaches
    // nothing the workspace bans, and names `js-sys` and `wasm-bindgen` on
    // wasm32-unknown-unknown alone. Every database behind such a binding is
    // a SQLite, so it holds its statements to what the backends over SQLite
    // share, a rank below it.
    at(
        2,
        Row::new(
            STORE_JS,
            Layer::Edges,
            Role::Adapter {
                of: "lunarlight-store",
            },
        ),
    ),
    // What the backends over one database share, out of the port crate so
    // that the ports hold nothing of one database and a store that keeps
    // neither builds neither. Each reaches nothing the workspace bans, and
    // stands a rank above `store` as an adapter does.
    at(
        1,
        Row::new(
            STORE_POSTGRES_DIALECT,
            Layer::Edges,
            Role::Adapter {
                of: "lunarlight-store",
            },
        ),
    ),
    at(
        1,
        Row::new(
            STORE_SQLITE_DIALECT,
            Layer::Edges,
            Role::Adapter {
                of: "lunarlight-store",
            },
        ),
    ),
    // The three backends behind a JavaScript binding are written with it,
    // a rank above it, and the two that are a SQLite read its counts as
    // every backend over SQLite does.
    at(
        3,
        adapter("lunarlight-store-d1", Layer::Edges, "lunarlight-store"),
    ),
    at(
        3,
        adapter("lunarlight-store-deno-kv", Layer::Edges, "lunarlight-store"),
    ),
    at(
        3,
        adapter(
            "lunarlight-store-durable-object",
            Layer::Edges,
            "lunarlight-store",
        ),
    ),
    at(
        1,
        adapter(
            "lunarlight-store-dynamodb",
            Layer::Edges,
            "lunarlight-store",
        ),
    ),
    // A branch on GitHub, GitLab or Forgejo, written through `forge`'s
    // requests, each file stamped so its compare-and-set holds.
    at(
        1,
        adapter("lunarlight-store-forge", Layer::Edges, "lunarlight-store"),
    ),
    // Its TLS is `native`'s, which every native adapter shares, and what
    // the server says is read as every backend over Postgres reads it,
    // each a rank below it.
    at(
        2,
        adapter(
            "lunarlight-store-postgres",
            Layer::Edges,
            "lunarlight-store",
        ),
    ),
    // Spin gives a component a SQLite and reaches a Postgres server, each
    // read as the backends over it read it, a rank below it.
    at(
        2,
        adapter("lunarlight-store-spin", Layer::Edges, "lunarlight-store"),
    ),
    // What SQLite says is read as every backend over it reads it, a rank
    // below it.
    at(
        2,
        adapter("lunarlight-store-sqlite", Layer::Edges, "lunarlight-store"),
    ),
    // A workspace of its own, `standalone/lunarlight-store-fastly-kv`:
    // Fastly's library brings second versions of crates the root's lockfile
    // holds one of.
    at(
        1,
        adapter(
            "lunarlight-store-fastly-kv",
            Layer::Edges,
            "lunarlight-store",
        ),
    ),
    // Files below a directory: the port and the rules of its paths, which
    // name `glob` for whether a path stays below its root. The grants of a
    // directory a signed route serves, behind a feature, are `crypto`'s JWS,
    // timed by `clock`, over `http`'s media types.
    core("lunarlight-files", Layer::Edges),
    // The files port over the host's file system, through the directory-handle
    // calls on Unix, with an archive `tar` reads, out of `gzip` where it is
    // packed, unpacked below it.
    at(
        1,
        adapter("lunarlight-files-std", Layer::Edges, "lunarlight-files"),
    ),
    // The files port kept in a bucket of S3's, or of any service that speaks
    // its API, through `aws`'s requests over any client.
    at(
        1,
        adapter("lunarlight-files-s3", Layer::Edges, "lunarlight-files"),
    ),
    // The files port kept in a Cloudflare R2 bucket, through the binding a
    // Worker has to it.
    at(
        1,
        adapter("lunarlight-files-r2", Layer::Edges, "lunarlight-files"),
    ),
    // The files port kept on one branch of a repository on a forge, through
    // `forge`'s requests over any client.
    at(
        1,
        adapter("lunarlight-files-forge", Layer::Edges, "lunarlight-files"),
    ),
    // A lock between processes, a claim that says who holds it kept through
    // `files`' port, a rank below it. A waiter counts time by `clock`'s
    // timer alone.
    at(1, core("lunarlight-claim", Layer::Edges)),
    // Whether the holder of a claim lives, told by a lock on a file of the
    // host's. Its processes contend over `files-std` in its tests, a rank
    // below it as the claim is.
    at(
        2,
        adapter("lunarlight-claim-std", Layer::Edges, "lunarlight-claim"),
    ),
    // A program a machine's manager keeps running: its definition is
    // written through `files`' port, a rank below it, and marked as
    // `config` marks a file that is wholly the caller's.
    at(1, core("lunarlight-daemon", Layer::Edges)),
    // The managers' own programs run on this machine, with the definitions
    // in a directory `files-std` keeps, a rank below it as the daemon is.
    at(
        2,
        adapter("lunarlight-daemon-std", Layer::Edges, "lunarlight-daemon"),
    ),
    // Messages of an application's own type, tried again by the rule `pace`
    // decides failed work by, and marked as done in `store`'s keys and
    // values or kept in a table of its SQL. Its table is tested over SQLite,
    // through `store-sqlite`, which it stands a rank above.
    at(3, core("lunarlight-queue", Layer::Edges)),
    // Statements written by hand over `store`'s SQL port, with typed values
    // and rows, pages written through `serde`, and migrations run once under
    // its lease. It is tested over SQLite, through `store-sqlite`, which it
    // stands a rank above.
    at(3, core("lunarlight-sql", Layer::Edges)),
    // Work in steps that survives a restart, each record kept in `store`'s
    // keys and values under its lease, a try decided by the rule `pace`
    // decides failed work by.
    at(1, core("lunarlight-workflow", Layer::Edges)),
    // A mailer over an SMTP server or a provider's API, as `mail` writes
    // each message, whose failure is one `pace` decides a try by.
    at(1, core("lunarlight-mailer", Layer::Edges)),
    // Who a request is from: sessions and sign-ins kept in a store's keys
    // and values, each way of signing in as its engine speaks it, and the
    // refusals, read from and answered as the `http` crate's types.
    at(1, core("lunarlight-signin", Layer::Edges)),
    // The notices of `signin` sent as mail: its port for them, implemented
    // over a mailer of `mailer`.
    at(2, core("lunarlight-signin-mailer", Layer::Edges)),
    // The webhooks an application sends: signed by `webhook`, sent through
    // `egress`, each subscriber's waiting in a queue of `queue`'s table,
    // which it stands a rank above.
    at(4, core("lunarlight-webhook-sender", Layer::Edges)),
    // The golden files: a fixture directory is listed and read, an opt-in
    // variable asks for the goldens to be written again, and the tests make
    // their own directories to read. A test's scratch directory is made
    // under the system's temporary directory where nothing stood, and
    // removed when the test ends. A port on loopback is bound and held,
    // never accepted from, for the test of a client's time to connect,
    // behind its `silent` feature. A program is started for the test that
    // runs one, behind its `program` feature, so that a crate which starts
    // none lifts no ban for its tests. Its fake bucket and its scripted
    // databases are the host's a test of the Spin backends runs over, so it
    // names that adapter, behind its `store-spin` feature, and its fake
    // function and fake server are what Lambda's runtime is handed, so it
    // names that adapter, behind its `aws-lambda` feature: a fake of what
    // an adapter is built on is written against the adapter's own trait.
    Component {
        adapters: &["lunarlight-aws-lambda", "lunarlight-store-spin"],
        ..ambient(
            TESTKIT,
            Layer::Proof,
            &[
                "std::env::var_os",
                "std::env::temp_dir",
                "std::fs::read",
                "std::fs::read_dir",
                "std::fs::write",
                "std::fs::create_dir",
                "std::fs::create_dir_all",
                "std::fs::remove_dir_all",
                "std::net::TcpListener",
                "std::process::Command",
            ],
        )
    },
    core(CASSETTE, Layer::Proof),
    core("lunarlight-doctor", Layer::Proof),
    // Moth, the framework built over the components (ADR-0012): no crate
    // above names one of its crates, and each keeps the list of outside
    // crates it may name in its row, so that taking another is a change
    // to that row alone. Its core routes over the `http` crate's types, and
    // reads a JSON body into an application's types and writes an answer
    // from them through `serde` and `serde_json`.
    Component {
        outside: Some(&["http", "serde", "serde_json"]),
        ..core("lunarlight-moth", Layer::Moth)
    },
    // Its feature crates, each a part an application may leave out, built
    // for both wasm32 targets with no runtime. Each is held to an empty
    // list until the box that builds it says what it takes: auth reads a
    // request's headers and writes its answer's in the `http` crate's
    // types, as the core does, and otel reads a request's `traceparent`
    // so, hands each attribute to the redactor as a `serde_json` value,
    // and reads a collector's answer as one.
    Component {
        outside: Some(&[]),
        ..core("lunarlight-moth-sql", Layer::MothFeatures)
    },
    Component {
        outside: Some(&[]),
        ..core("lunarlight-moth-queue", Layer::MothFeatures)
    },
    Component {
        outside: Some(&[]),
        ..core("lunarlight-moth-workflow", Layer::MothFeatures)
    },
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-webhook", Layer::MothFeatures)
    },
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-auth", Layer::MothFeatures)
    },
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-otel", Layer::MothFeatures)
    },
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-contract", Layer::MothFeatures)
    },
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-files", Layer::MothFeatures)
    },
    // The routes of a built single-page app, whose engine is `spa`: an
    // answer of its in the `http` crate's types.
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-spa", Layer::MothFeatures)
    },
    // The language of a request's reader, found in its headers, and the
    // messages of `catalog` told in it.
    Component {
        outside: Some(&["http"]),
        ..core("lunarlight-moth-locale", Layer::MothFeatures)
    },
    // Tools for assistants read a tool's arguments and write what it gives
    // by the schemas of the contract's `Typed`, so they stand a rank above
    // the contract.
    Component {
        rank: 1,
        outside: Some(&["http", "serde", "serde_json"]),
        ..core("lunarlight-moth-mcp", Layer::MothFeatures)
    },
    // Its hosts, the one kind of crate of Moth that names a runtime: each
    // turns its own request into an `http` crate `Request` and back, over
    // its host's own library. A native process is served by `hyper` over
    // `tokio`, through `hyper-util`'s bridge from tokio's connections and
    // timer to hyper's, its choice of HTTP/1.1 or HTTP/2 by a connection's
    // first bytes, and its stop that lets each connection finish; and over
    // `tokio-rustls` where the process ends TLS itself.
    Component {
        outside: Some(&["http", "hyper", "hyper-util", "tokio", "tokio-rustls"]),
        ..Row::new("lunarlight-moth-tokio", Layer::MothHosts, Role::Host)
    },
    // A Worker, through `worker`, and through the crates the kit's Workers
    // adapters reach the runtime with: `js-sys`, `wasm-bindgen` and its
    // futures, and `send_wrapper`'s claim that a value is used on the
    // thread it was made on.
    Component {
        outside: Some(&[
            "http",
            "js-sys",
            "send_wrapper",
            "wasm-bindgen",
            "wasm-bindgen-futures",
            "worker",
        ]),
        ..Row::new("lunarlight-moth-workers", Layer::MothHosts, Role::Host)
    },
    // A Spin component, through `wasip2`'s `wasi:http` and the world of
    // Spin's cron trigger bound by `wit-bindgen`, as the kit's Spin adapters
    // reach their host.
    Component {
        outside: Some(&["http", "wasip2", "wit-bindgen"]),
        ..Row::new("lunarlight-moth-spin", Layer::MothHosts, Role::Host)
    },
    // A Fastly Compute service, through `fastly`. A workspace of its own,
    // `standalone/lunarlight-moth-fastly`, beside the adapters it gives the
    // application: Fastly's library brings second versions of crates the
    // root's lockfile holds one of.
    Component {
        outside: Some(&["fastly", "http"]),
        ..Row::new("lunarlight-moth-fastly", Layer::MothHosts, Role::Host)
    },
    // An AWS Lambda function, through the runtime of `aws-lambda`, driven
    // on one thread of `tokio`'s, which the requests of its clients of
    // `egress-reqwest` need; `jiff` reads the instant a rule fired at.
    Component {
        outside: Some(&["http", "jiff", "tokio"]),
        ..Row::new("lunarlight-moth-lambda", Layer::MothHosts, Role::Host)
    },
    // Its commands: a tool that drives an application, so it stands on the
    // hosts' line, where it may name the feature crates whose commands it
    // runs, as a host names those whose ports it gives. It is a core crate
    // all the same, reaching no runtime, and reads the command line with
    // `clap`; `jiff` reads the instant a job is run for.
    Component {
        outside: Some(&["clap", "jiff"]),
        ..core("lunarlight-moth-cli", Layer::MothHosts)
    },
    // Its derives: procedural macros, built for the machine that compiles an
    // application and never for where it runs, so no core crate. The crate
    // is a layer of its own above every other crate of Moth, so that none
    // of them names it, for its tests either: the `impl` a derive writes is
    // written by hand against public API everywhere in Moth, and only an
    // application takes the shorter spelling. Its own tests name the
    // crates whose traits it writes. `syn` reads the struct and
    // `quote` writes the `impl`, over `proc-macro2`'s tokens.
    Component {
        outside: Some(&["proc-macro2", "quote", "syn"]),
        ..Row::new("lunarlight-moth-derive", Layer::MothDerive, Role::Host)
    },
    // The engines as a PHP extension: glue to PHP through ext-php-rs, built
    // against a PHP and run there by its own step. A workspace of its own,
    // `bindings/php`, which the architecture tests read beside this one. The
    // one crate that may hold `unsafe` (SPEC 2.1, principle 6), each block
    // under its reason.
    // Its README says how it is built and loaded, which is written by hand.
    // It reaches every engine through the bridge, a binding of its own
    // layer and a rank below it, as the wasm module does. Its suite is
    // PHP's, which its one Rust test starts with the library cargo built,
    // the ban it lifts.
    Component {
        rank: 1,
        unsafe_allowed: true,
        bans: Bans::Lifts(&["std::process::Command"]),
        readme: Readme::ByHand,
        ..Row::new("lunarlight-php", Layer::Bindings, Role::Host)
    },
    // The engines as one surface of JSON and bytes, which a binding to any
    // other language is a layer over. Plain Rust, built and tested with the
    // workspace on the host, and its README is its crate doc.
    Row::new(BRIDGE, Layer::Bindings, Role::Host),
    // The engines as a C ABI, and a secret as a handle beside them: glue to
    // C through the bridge, a binding of its own layer, built as a native
    // library and for wasm32 by its own step. The other crate that may hold
    // `unsafe` (SPEC 2.1, principle 6), where it reads what a C caller
    // lends and frees what it gives back, each block under its reason. Its
    // README is its crate doc.
    Component {
        rank: 1,
        unsafe_allowed: true,
        ..Row::new("lunarlight-c", Layer::Bindings, Role::Host)
    },
    // The engines as a Python extension: glue to Python through PyO3 over
    // the bridge, which maturin builds into a wheel for each platform. A
    // workspace of its own, `bindings/python`, without `unsafe`: PyO3's
    // macros write what they need. Its README is its crate doc.
    at(
        1,
        Row::new("lunarlight-python", Layer::Bindings, Role::Host),
    ),
    // The engines as one WebAssembly module: glue between a JavaScript host
    // and the bridge, built and run there by its own step. Its README is
    // written by hand, as the PHP extension's is.
    Component {
        rank: 1,
        readme: Readme::ByHand,
        ..Row::new("lunarlight-wasm", Layer::Bindings, Role::Host)
    },
    // The engines as a WebAssembly component: glue between a WIT world and
    // the bridge, for wasm32-wasip2 alone. Its README is its crate doc.
    at(1, Row::new("lunarlight-wit", Layer::Bindings, Role::Host)),
    // Every component in one dependency, each behind a feature of its short
    // name. It holds no code, and its README is its crate doc. It reaches
    // the runtimes its adapters do, so it is no core crate: its layer
    // features build for wasm32, and `umbrella` holds what it names.
    Row::new(UMBRELLA, Layer::Umbrella, Role::Host),
    Component {
        // The fuzz targets, the workspace `fuzz`: each reports a fault by
        // reaching a panic, so the ban on stopping the process is not theirs.
        stops_allowed: true,
        ..harness("lunarlight-fuzz")
    },
    // The program that answers for the Rust crate, so that the tests of a
    // TypeScript package can hold their own answers against it. It is a
    // workspace of its own, built by nothing but its script.
    harness("lunarlight-redact-probe"),
    Component {
        // The quality baseline a project runs in its CI.
        bans: Bans::Lifts(lifted::CHECK),
        ..Row::new("lunarlight-check", Layer::Tools, Role::Host)
    },
    Component {
        // The command that has a browser on this machine shoot the marked
        // elements of pages.
        bans: Bans::Lifts(lifted::SHOTS),
        ..Row::new("lunarlight-shots", Layer::Tools, Role::Host)
    },
    Component {
        // The command that makes a crate for the browser into the files
        // `spa` serves.
        bans: Bans::Lifts(lifted::BUNDLE),
        ..Row::new("lunarlight-bundle", Layer::Tools, Role::Host)
    },
    Component {
        // The command a script asks registries, versions and forges by. It
        // reads its arguments alone; `lifted::ASK` says why it needs no more.
        bans: Bans::Lifts(lifted::ASK),
        ..Row::new("lunarlight-ask", Layer::Tools, Role::Host)
    },
    Component {
        // It reads the manifests and the sources from disk. Its README says
        // how another workspace takes it, which is written by hand. Its
        // tests hold each crate's messages, and the code written of them,
        // through `catalog`.
        siblings: &["lunarlight-catalog"],
        bans: Bans::Own,
        readme: Readme::ByHand,
        ..Row::new("lunarlight-arch", Layer::Tooling, Role::Tooling)
    },
];
