//! The rows of the layer of values.

use crate::layout::{Role, Row};
use crate::table::{Component, Layer, PROBLEM, at, core};

/// Every crate of the layer of values.
pub(super) const VALUES: &[Component] = &[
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
    // holds a path to the rule of `glob`, below it, and refuses as `lines`'
    // `ByteRefusal`, in the layer below.
    at(1, core("lunarlight-tar", Layer::Values)),
    // `gzip` converts its error in the same way, behind the same feature,
    // and refuses as `lines`' `ByteRefusal`, in the layer below.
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
    // What a vendor's own words for a refusal mean, the same to every
    // client of the vendor: Google's to `mail`, `translate` and `llm`. Its
    // set of meanings is written by `named`, in the layer below, and it
    // names nothing of its own layer.
    core("lunarlight-vendors", Layer::Values),
    // `json` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-json", Layer::Values)),
    // `yaml` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-yaml", Layer::Values)),
    // A TOML file read and edited in place, and its string writer.
    // `toml` converts its error in the same way, behind the same feature.
    at(1, core("lunarlight-toml", Layer::Values)),
    // A Worker's Wrangler file read for what it deploys, through `toml` and
    // `json`, a rank below.
    at(2, core("lunarlight-wrangler", Layer::Values)),
    Component {
        // `crypto` converts its errors in the same way, behind the same
        // feature, and reads a JWK, a JWS's header and a token's claims
        // through `json`'s reader of a stranger's text, a rank below it,
        // so a key written twice is one refusal in every reader. Its
        // vectors are answered through its pure-Rust adapter, a rank above
        // it, which only its tests can name: the adapter is built on
        // `crypto`, and cargo takes that circle from a dev-dependency
        // alone. It is the one sibling a row lists.
        rank: 2,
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
    // A type with its schema beside it, and the document the types it names
    // are together, read by `schema`; its formats are held to `codegen`'s
    // widths, a rank below it. It converts its error behind the same feature.
    at(4, core("lunarlight-typed", Layer::Values)),
    // An event as CloudEvents 1.0 writes one, in JSON and over HTTP. It
    // converts its error behind the same feature, reads its document
    // through `json` and its message's headers through `http`, each a rank
    // below it, holds a URI to `http`'s grammar and a moment to
    // `calendar`'s, below the layer, and carries a span's context as
    // `http`'s trace context.
    at(2, core("lunarlight-cloudevents", Layer::Values)),
    // A program's log lines, each part passed through a redactor that
    // `trace` names by a trait of its own, a rank below it, so that `redact`,
    // above the layer, is one; written as words or as JSON lines, each text
    // quoted as `json` quotes one and each character that shows as nothing
    // escaped as `shown` names it. Its levels and its forms are found by
    // their names through `named`. It has no error.
    at(4, core("lunarlight-log", Layer::Values)),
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
        3,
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
        4,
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
        4,
        Row::new(
            "lunarlight-crypto-webcrypto",
            Layer::Values,
            Role::Adapter {
                of: "lunarlight-crypto",
            },
        ),
    ),
];
