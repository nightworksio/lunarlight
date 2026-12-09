//! The one table that places every crate of Lunarlight's workspace.
//!
//! The rules read their facts about this workspace from [`TABLE`]: which
//! layer a crate is in, whether it is a core crate or a runtime adapter,
//! which crates of its own layer it may name, which adapters a core crate
//! may name for more than its tests, whether it may hold `unsafe`,
//! which of the workspace's bans on ambient I/O it is under, what no core
//! crate may reach, and what the core crates of a layer may name from
//! outside. A package that adds or moves a crate changes a row
//! of [`COMPONENTS`] and nothing else. SPEC 2.2 is the prose form of this
//! table, and the two change together.

use crate::layout::{Allows, Bans, Reach, Role, Row, Table};
use crate::spec::{Binding, Language, Part, Spec};
use crate::umbrella::{Carrier, Carriers};

/// The layers of SPEC 2.2, lowest first.
///
/// The order of the variants is the order of the layers: a crate may name a
/// crate whose layer compares as less than its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// L0: `secret`, `clock`, `rand`, `lines`, `glob`, `port`, `shown`,
    /// `backoff`. `secret`, `clock`, `shown` and `backoff` also exist in PHP
    /// and TypeScript, and `glob` in PHP.
    Base,
    /// L1: `http`, `problem`, `locale`, `xml`, `json`, `yaml`, `crypto`,
    /// `sse`, `version`, `schedule`, `codegen`, and the adapter of
    /// `crypto`. `http`, `problem`, `locale`, `json`, `yaml`, `sse`,
    /// `schedule`, `codegen` and `crypto` also exist in PHP and
    /// TypeScript, and so does the adapter, which signs and checks Ed25519,
    /// agrees keys on P-256 and seals push messages there.
    Values,
    /// L2: `redact`, `webhook`, `statement`, `messageformat`, `facts`,
    /// `markdown`, `aws`, `feed`, `signature`, `oauth`, `codeowners`, `hls`,
    /// `ci`, `oci`, `mail`, `gateway`, `forge`, `config`. These are the engines, and
    /// they answer the shared vectors. `redact`, `webhook`, `statement`,
    /// `oauth`, `mail`, `gateway`, `forge`, `config` and `messageformat` also
    /// exist in PHP and TypeScript, and `codeowners` in PHP.
    Engines,
    /// L3: `egress`, `pace`, `store`, `files` and `activitypub`, and the
    /// runtime adapters of `egress`, `store` and `files`. `activitypub` also
    /// exists in PHP and TypeScript.
    Edges,
    /// L4: `testkit`, `cassette`, `doctor`. `cassette` and `doctor` also
    /// exist in PHP and TypeScript.
    Proof,
    /// Above the five layers: the `lunarlight` crate, which re-exports
    /// every component behind a feature of its own (ADR-0011). It names
    /// every component and nothing else, and only a binding or a harness
    /// may name it.
    Umbrella,
    /// Above the umbrella: the bindings that carry the engines to another
    /// language, `php` for PHP and `wasm` for JavaScript hosts, and
    /// `bridge`, the surface of JSON and bytes that a binding to any other
    /// language is a layer over. They may name any component and the
    /// umbrella, and no component names them; a binding names `bridge`
    /// where its row says so.
    Bindings,
    /// Above the bindings: the programs that run the components to prove
    /// them, which are the fuzz targets and the probes that answer for Rust
    /// where another language's tests ask. They may name any component, and
    /// nothing names them.
    Harnesses,
    /// Outside the order: the tooling that checks the workspace. It names no
    /// component, and no component names it.
    Tooling,
}

/// A row of Lunarlight's table: a component, or the tooling.
pub type Component = Row<Layer>;

const fn core(name: &'static str, layer: Layer) -> Component {
    Row::new(name, layer, Role::Core)
}

/// A core crate whose purpose includes a reach into the host that the
/// workspace's `clippy.toml` bans everywhere else. It carries a
/// `clippy.toml` of its own that repeats every ban but `lifted`, and the
/// comment at the top of that file says why each is needed.
const fn ambient(name: &'static str, layer: Layer, lifted: &'static [&'static str]) -> Component {
    Component {
        bans: Bans::Lifts(lifted),
        ..core(name, layer)
    }
}

const fn adapter(name: &'static str, layer: Layer, of: &'static str) -> Component {
    Component {
        bans: Bans::Own,
        ..Row::new(name, layer, Role::Adapter { of })
    }
}

/// A program that runs the components to prove them.
const fn harness(name: &'static str) -> Component {
    Row::new(name, Layer::Harnesses, Role::Host)
}

/// Every crate of the root workspace and of each of [`WORKSPACES`]. A crate
/// that is not listed here fails the placement rule, and so does a row
/// whose crate no longer exists.
pub const COMPONENTS: &[Component] = &[
    // The environment-backed `Secrets` reads the environment and the files
    // it names. Its port is written by `port`, a sideways edge SPEC 2.2
    // lists.
    Component {
        siblings: &[PORT],
        ..ambient(
            "lunarlight-secret",
            Layer::Base,
            &["std::env::vars_os", "std::fs::read_to_string"],
        )
    },
    // The system clock reads the host's time. Its ports are written by
    // `port` in the same way.
    Component {
        siblings: &[PORT],
        ..ambient(
            "lunarlight-clock",
            Layer::Base,
            &["std::time::SystemTime::now"],
        )
    },
    // The system source of random bytes asks the host through getrandom,
    // which the workspace's file does not ban. Its port is written by
    // `port` in the same way.
    Component {
        siblings: &[PORT],
        ..core("lunarlight-rand", Layer::Base)
    },
    core("lunarlight-lines", Layer::Base),
    core("lunarlight-glob", Layer::Base),
    // Text from elsewhere, written so that a terminal or a log shows what it
    // is. Its lines end where `lines` ends them, a sideways edge SPEC 2.2
    // lists: `lines` names nothing, so no circle can close through it.
    Component {
        siblings: &["lunarlight-lines"],
        ..core("lunarlight-shown", Layer::Base)
    },
    // How long to wait before trying again, and the share of a wait a draw
    // moves it by. It names nothing: the caller brings the draw.
    core("lunarlight-backoff", Layer::Base),
    // The plumbing every port has: the boxed future, the twin and the
    // forwards, written by one declarative macro. It names nothing, so the
    // ports of its own layer are written with it.
    core(PORT, Layer::Base),
    Component {
        // `http` converts its error into a `Problem` behind its `problem`
        // feature, a sideways edge SPEC 2.2 lists.
        siblings: &[PROBLEM],
        ..core("lunarlight-http", Layer::Values)
    },
    core(PROBLEM, Layer::Values),
    Component {
        // `locale` converts its error in the same way, behind the same
        // feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-locale", Layer::Values)
    },
    Component {
        // `xml` converts its error in the same way, behind the same feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-xml", Layer::Values)
    },
    Component {
        // `json` converts its error in the same way, behind the same feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-json", Layer::Values)
    },
    Component {
        // `yaml` converts its error in the same way, behind the same feature.
        siblings: &[PROBLEM],
        ..core("lunarlight-yaml", Layer::Values)
    },
    Component {
        // `crypto` converts its errors in the same way, behind the same
        // feature. Its vectors are answered through its pure-Rust adapter,
        // which only its tests can name: the adapter is built on `crypto`,
        // and cargo takes that circle from a dev-dependency alone.
        siblings: &[PROBLEM, "lunarlight-crypto-rustcrypto"],
        ..core("lunarlight-crypto", Layer::Values)
    },
    // Server-Sent Events, read, written and resumed. It names nothing but
    // `problem`, behind the same feature.
    Component {
        siblings: &[PROBLEM],
        ..core("lunarlight-sse", Layer::Values)
    },
    // Versions of four schemes, read and ordered. It names nothing but
    // `problem`, behind the same feature.
    Component {
        siblings: &[PROBLEM],
        ..core("lunarlight-version", Layer::Values)
    },
    // Cron expressions and quiet hours on a zone's wall clock, over `jiff`
    // and `clock`'s port. It names nothing else but `problem`, behind the
    // same feature.
    Component {
        siblings: &[PROBLEM],
        ..core("lunarlight-schedule", Layer::Values)
    },
    // What a code generator writes for each language: names, string
    // literals, and lines with doc comments. It names nothing but `shown`,
    // in the layer below, for the characters it escapes.
    core("lunarlight-codegen", Layer::Values),
    // Signing, verifying and sealing in pure Rust. The libraries it does
    // them with stay out of `crypto`, and out of the list of what a core
    // crate of the layer may name. It needs no runtime and no C compiler,
    // so it builds for both wasm32 targets, beneath every core crate that
    // names it.
    Row::new(
        "lunarlight-crypto-rustcrypto",
        Layer::Values,
        Role::Adapter {
            of: "lunarlight-crypto",
        },
    ),
    core("lunarlight-redact", Layer::Engines),
    core("lunarlight-webhook", Layer::Engines),
    core("lunarlight-statement", Layer::Engines),
    core("lunarlight-messageformat", Layer::Engines),
    core("lunarlight-facts", Layer::Engines),
    core("lunarlight-markdown", Layer::Engines),
    // AWS's signatures and endpoints, over `http`'s request.
    core("lunarlight-aws", Layer::Engines),
    core("lunarlight-feed", Layer::Engines),
    // Signatures that travel with a message, over `http`'s structured
    // fields and `json`'s canonical form.
    core("lunarlight-signature", Layer::Engines),
    // OAuth 2.0 token requests and their answers, over `http`'s request
    // and response and `crypto`'s signer.
    core("lunarlight-oauth", Layer::Engines),
    // A CODEOWNERS file as each forge reads it, over `glob`.
    core("lunarlight-codeowners", Layer::Engines),
    // HLS playlists read, their addresses resolved and rewritten, over
    // `lines` and `secret`.
    core("lunarlight-hls", Layer::Engines),
    // Which CI a job runs in, and what it writes to the CI's log.
    core("lunarlight-ci", Layer::Engines),
    // The OCI Distribution API as requests and answers, over `http`'s
    // request and challenges, with a tag read by `version`.
    core("lunarlight-oci", Layer::Engines),
    // Mail as values: messages written as RFC 5322 writes them, and an
    // SMTP dialogue that sends and reads bytes it is handed.
    core("lunarlight-mail", Layer::Engines),
    // Discord's Gateway and Slack's Socket Mode as sessions that do no I/O,
    // over `http`'s request and response and `json`'s reader.
    core("lunarlight-gateway", Layer::Engines),
    // GitHub's, GitLab's and Forgejo's REST APIs as requests and answers,
    // over `http`'s request, response and links.
    core("lunarlight-forge", Layer::Engines),
    // Files other programs own, edited a value at a time: `.env` and INI
    // files, regions and a marker of whose a file is, and a value at a
    // dotted path in YAML through `yaml`'s edits.
    core("lunarlight-config", Layer::Engines),
    core("lunarlight-egress", Layer::Edges),
    adapter(
        "lunarlight-egress-reqwest",
        Layer::Edges,
        "lunarlight-egress",
    ),
    adapter("lunarlight-egress-fetch", Layer::Edges, "lunarlight-egress"),
    adapter("lunarlight-egress-spin", Layer::Edges, "lunarlight-egress"),
    core("lunarlight-pace", Layer::Edges),
    core("lunarlight-store", Layer::Edges),
    // What the backends behind a JavaScript binding share, out of the port
    // crate so that a change to it is no change to the ports. It reaches
    // nothing the workspace bans, and names `js-sys` and `wasm-bindgen` on
    // wasm32-unknown-unknown alone.
    Row::new(
        STORE_JS,
        Layer::Edges,
        Role::Adapter {
            of: "lunarlight-store",
        },
    ),
    // The three backends behind a JavaScript binding are written with it.
    Component {
        siblings: &[STORE_JS],
        ..adapter("lunarlight-store-d1", Layer::Edges, "lunarlight-store")
    },
    Component {
        siblings: &[STORE_JS],
        ..adapter("lunarlight-store-deno-kv", Layer::Edges, "lunarlight-store")
    },
    Component {
        siblings: &[STORE_JS],
        ..adapter(
            "lunarlight-store-durable-object",
            Layer::Edges,
            "lunarlight-store",
        )
    },
    adapter(
        "lunarlight-store-dynamodb",
        Layer::Edges,
        "lunarlight-store",
    ),
    adapter(
        "lunarlight-store-postgres",
        Layer::Edges,
        "lunarlight-store",
    ),
    adapter("lunarlight-store-spin", Layer::Edges, "lunarlight-store"),
    adapter("lunarlight-store-sqlite", Layer::Edges, "lunarlight-store"),
    // A workspace of its own, `standalone/lunarlight-store-fastly-kv`:
    // Fastly's library brings second versions of crates the root's lockfile
    // holds one of.
    adapter(
        "lunarlight-store-fastly-kv",
        Layer::Edges,
        "lunarlight-store",
    ),
    // Files below a directory: the port and the rules of its paths, which
    // name `glob` for whether a path stays below its root.
    core("lunarlight-files", Layer::Edges),
    // The files port over the host's file system, through the directory-handle
    // calls on Unix.
    adapter("lunarlight-files-std", Layer::Edges, "lunarlight-files"),
    // ActivityPub's documents, inbox checks and deliveries, over
    // `signature`'s `cavage`, which is an engine, so it stands above them.
    core("lunarlight-activitypub", Layer::Edges),
    // The golden files: a fixture directory is listed and read, an opt-in
    // variable asks for the goldens to be written again, and the tests make
    // their own directories to read. Its fake bucket is the host's store a
    // test of the Spin backend runs over, so it names that adapter, behind
    // its `store-spin` feature: a fake of what an adapter is built on is
    // written against the adapter's own trait.
    Component {
        adapters: &["lunarlight-store-spin"],
        ..ambient(
            TESTKIT,
            Layer::Proof,
            &[
                "std::env::var_os",
                "std::fs::read",
                "std::fs::read_dir",
                "std::fs::write",
                "std::fs::create_dir_all",
            ],
        )
    },
    core(CASSETTE, Layer::Proof),
    core("lunarlight-doctor", Layer::Proof),
    // The engines as a PHP extension: glue to PHP through ext-php-rs, built
    // against a PHP and run there by its own step. A workspace of its own,
    // `bindings/php`, which the architecture tests read beside this one. The
    // one crate that may hold `unsafe` (SPEC 2.1, principle 6), each block
    // under its reason.
    // Its README says how it is built and loaded, which is written by hand.
    Component {
        unsafe_allowed: true,
        readme_by_hand: true,
        ..Row::new("lunarlight-php", Layer::Bindings, Role::Host)
    },
    // The engines as one surface of JSON and bytes, which a binding to any
    // other language is a layer over. Plain Rust, built and tested with the
    // workspace on the host, and its README is its crate doc.
    Row::new(BRIDGE, Layer::Bindings, Role::Host),
    // The engines as one WebAssembly module: glue to a JavaScript host,
    // built and run there by its own step rather than as a core crate.
    // Its README is written by hand, as the PHP extension's is. It reaches
    // every engine through the bridge, a binding of its own layer.
    Component {
        siblings: &[BRIDGE],
        readme_by_hand: true,
        ..Row::new("lunarlight-wasm", Layer::Bindings, Role::Host)
    },
    // The fuzz targets, the workspace `fuzz`: each reports a fault by
    // reaching a panic, so the ban on stopping the process is not theirs.
    // Every component in one dependency, each behind a feature of its short
    // name. It holds no code, and its README is its crate doc. It reaches
    // the runtimes its adapters do, so it is no core crate: its layer
    // features build for wasm32, and `umbrella` holds what it names.
    Row::new(UMBRELLA, Layer::Umbrella, Role::Host),
    Component {
        stops_allowed: true,
        ..harness("lunarlight-fuzz")
    },
    // The programs that answer for the Rust crate, so that the tests of a
    // TypeScript package can hold their own answers against them. Each is a
    // workspace of its own, built by nothing but its script.
    harness("lunarlight-problem-probe"),
    harness("lunarlight-redact-probe"),
    Component {
        // It reads the manifests and the sources from disk. Its README says
        // how another workspace takes it, which is written by hand.
        bans: Bans::Own,
        readme_by_hand: true,
        ..Row::new("lunarlight-arch", Layer::Tooling, Role::Tooling)
    },
];

/// The Cargo workspaces below the root's, each by its directory. The rules
/// read every one beside the root's, and a manifest with a `[workspace]`
/// table that is not listed here fails.
pub const WORKSPACES: &[&str] = &[
    "bindings/php",
    "fuzz",
    "packages/ts/problem/test/rust/probe",
    "packages/ts/redact/test/rust/probe",
    "standalone/lunarlight-store-fastly-kv",
];

/// The crate that re-exports every component.
pub const UMBRELLA: &str = "lunarlight";

/// The features that turn on a layer's core crates, in the `lunarlight`
/// crate and in each binding that carries a component of the layer.
pub const LAYER_FEATURES: &[(Layer, &str)] = &[
    (Layer::Base, "base"),
    (Layer::Values, "values"),
    (Layer::Engines, "engines"),
    (Layer::Edges, "edges"),
    (Layer::Proof, "proof"),
];

/// The crates that carry components behind features of their short names
/// and a feature per layer, every one of them on by default (ADR-0011).
/// The `lunarlight` crate carries every component of its workspace and
/// re-exports each; a binding carries the ones it chooses.
pub const CARRIERS: Carriers<Layer> = Carriers {
    crates: &[
        Carrier {
            name: UMBRELLA,
            whole: true,
        },
        Carrier {
            name: "lunarlight-php",
            whole: false,
        },
        Carrier {
            name: BRIDGE,
            whole: false,
        },
        Carrier {
            name: "lunarlight-wasm",
            whole: false,
        },
    ],
    layers: LAYER_FEATURES,
    // `problem` converts the errors of every component that is on, and
    // `js` reaches the JavaScript host in each that has the feature.
    across: &["js", PROBLEM_FEATURE],
};

/// The feature of a component that converts its errors into a `Problem`.
const PROBLEM_FEATURE: &str = "problem";

/// The surface of JSON and bytes the bindings to other languages are
/// layers over.
const BRIDGE: &str = "lunarlight-bridge";

/// The crate that writes every port's plumbing.
const PORT: &str = "lunarlight-port";

/// The glue that the store backends behind a JavaScript binding share.
const STORE_JS: &str = "lunarlight-store-js";

/// The crate of fakes and conformance suites. It is only ever a
/// dev-dependency, and as one it may be named from any layer: a fake of a
/// port is how the crate that declares the port tests itself.
pub const TESTKIT: &str = "lunarlight-testkit";

/// The crate of recorded HTTP exchanges. As a dev-dependency it may be named
/// from any layer, so that a flow below it is held to a recording of the
/// real service. As any other kind of dependency it keeps to its layer.
pub const CASSETTE: &str = "lunarlight-cassette";

/// The crate of explained problems. A dependency on it is always optional,
/// so that no component forces it on anyone (SPEC 2.1, principle 5).
pub const PROBLEM: &str = "lunarlight-problem";

/// The crates a core crate may not reach through its normal dependencies:
/// the async runtimes and what they are built from, the calls that hold a
/// thread until a future is done, the macro that boxes every future, and
/// the HTTP stack that brings a runtime with it. None of them is there in a
/// Worker or a Spin component, so a core crate that reached one would build
/// for wasm32 and fail where it runs.
pub const RUNTIMES: &[Reach] = &[
    Reach {
        name: "tokio",
        what: "an async runtime",
    },
    Reach {
        name: "async-std",
        what: "an async runtime",
    },
    Reach {
        name: "smol",
        what: "an async runtime",
    },
    Reach {
        name: "actix-rt",
        what: "an async runtime, tokio on one thread",
    },
    Reach {
        name: "glommio",
        what: "an async runtime, a thread for each core over io_uring",
    },
    Reach {
        name: "async-executor",
        what: "the executor of an async runtime",
    },
    Reach {
        name: "async-global-executor",
        what: "an executor that starts threads of its own",
    },
    Reach {
        name: "futures-executor",
        what: "an executor whose `block_on` holds a thread until a future is done",
    },
    Reach {
        name: "async-io",
        what: "the reactor of an async runtime, on a thread of its own",
    },
    Reach {
        name: "mio",
        what: "the operating system's event queue, which a runtime is built on",
    },
    Reach {
        name: "async-trait",
        what: "the macro that boxes every future",
    },
    Reach {
        name: "reqwest",
        what: "an HTTP stack",
    },
    Reach {
        name: "hyper",
        what: "an HTTP stack",
    },
];

/// The outside crates the core crates of each layer may name, as a normal or
/// a build dependency. Whoever takes one component takes what it names, so a
/// crate joins a layer's list when a component of that layer needs it, and
/// the list is where that is read. A runtime adapter, a binding and the
/// tooling reach the outside by their purpose, and are held to no list.
pub const ALLOWS: &[Allows<Layer>] = &[
    Allows {
        layer: Layer::Base,
        // The host's random bytes and its time, a secret wiped when it is
        // dropped, and a value that serialises.
        outside: &["getrandom", "jiff", "js-sys", "serde", "zeroize"],
    },
    Allows {
        layer: Layer::Values,
        outside: &[
            "base64",
            "jiff",
            "quick-xml",
            // YAML's syntax as events, beneath `yaml`, which reads what
            // they mean and bounds what they expand to.
            "saphyr-parser",
            "serde",
            "serde_json",
            "zeroize",
        ],
    },
    Allows {
        layer: Layer::Engines,
        // The engines read what other systems write: each parser, digest
        // and table of a language's rules is named by the one engine that
        // reads with it.
        outside: &[
            "aho-corasick",
            "base16ct",
            "base64",
            "ed25519-compact",
            "fixed_decimal",
            "form_urlencoded",
            "hmac",
            "icu_calendar",
            "icu_datetime",
            "icu_decimal",
            "icu_list",
            "icu_locale_core",
            "icu_normalizer",
            "jiff",
            "markdown",
            "oxc_allocator",
            "oxc_ast",
            "oxc_ast_visit",
            "oxc_parser",
            "oxc_span",
            "php-ast",
            "php-lexer",
            "php-rs-parser",
            "proc-macro2",
            "regex",
            "saphyr-parser",
            "serde",
            "serde_json",
            "sha1",
            "sha2",
            "syn",
            "toml",
            "unicode-segmentation",
            "url",
            "zeroize",
        ],
    },
    Allows {
        layer: Layer::Edges,
        // `serde_json` reads and writes the requests and answers of
        // DynamoDB's API, for `store-dynamodb`.
        outside: &["base16ct", "jiff", "serde_json", "url"],
    },
    Allows {
        layer: Layer::Proof,
        outside: &[
            "aho-corasick",
            "base64",
            "form_urlencoded",
            "jiff",
            "serde",
            "serde_json",
            // The fingerprint `doctor` gives a finding in SARIF and in a
            // Code Quality report.
            "sha2",
        ],
    },
];

/// What every vector directory and every package name starts with.
pub const PREFIX: &str = "lunarlight-";

/// Lunarlight's workspace, as the rules read it.
pub const TABLE: Table<Layer> = Table {
    rows: COMPONENTS,
    workspaces: WORKSPACES,
    file: "crates/lunarlight-arch/src/table.rs",
    prefix: PREFIX,
    runtimes: RUNTIMES,
    allows: ALLOWS,
    refused: &[],
    dev_only: &[TESTKIT],
    tested_with: &[TESTKIT, CASSETTE],
    optional_only: &[PROBLEM],
    // Nothing is published before 0.1.0, which the root manifest says for
    // every crate at once.
    unpublished: false,
};

/// Where SPEC.md and the files of its layers name the components, and the
/// words they say which have twins in. SPEC 2.2's diagram has a line for
/// each layer, a file in `.docs/spec/` describes the components of each of
/// the five, and SPEC 2.3's table says which have a package in PHP and in
/// TypeScript and which the extension and the module carry.
pub const SPEC: Spec<Layer> = Spec {
    file: "SPEC.md",
    diagram: "### 2.2 ",
    bindings: "### 2.3 ",
    parts: &[
        Part {
            layer: Layer::Base,
            label: "L0 base",
            file: Some(".docs/spec/l0.md"),
        },
        Part {
            layer: Layer::Values,
            label: "L1 values",
            file: Some(".docs/spec/l1.md"),
        },
        Part {
            layer: Layer::Engines,
            label: "L2 engines",
            file: Some(".docs/spec/l2.md"),
        },
        Part {
            layer: Layer::Edges,
            label: "L3 edges",
            file: Some(".docs/spec/l3.md"),
        },
        Part {
            layer: Layer::Proof,
            label: "L4 proof",
            file: Some(".docs/spec/l4.md"),
        },
        Part {
            layer: Layer::Umbrella,
            label: "umbrella",
            file: None,
        },
        Part {
            layer: Layer::Bindings,
            label: "bindings",
            file: None,
        },
        Part {
            layer: Layer::Harnesses,
            label: "harnesses",
            file: None,
        },
    ],
    languages: &[
        Language {
            word: "PHP",
            column: "PHP",
            directory: "packages/php",
            manifest: "composer.json",
        },
        Language {
            word: "TS",
            column: "TypeScript",
            directory: "packages/ts",
            manifest: "package.json",
        },
    ],
    carriers: &[
        Binding {
            name: "lunarlight-php",
            word: "ext",
            column: "`ext-lunarlight`",
        },
        Binding {
            name: "lunarlight-wasm",
            word: "wasm",
            column: "wasm module",
        },
    ],
};

/// The row for `name`, if the table places it.
#[must_use]
pub fn component(name: &str) -> Option<&'static Component> {
    TABLE.row(name)
}

/// The core crates, in the table's order. These are the crates the wasm32
/// builds compile and the no-runtime rule reads.
pub fn core_crates() -> impl Iterator<Item = &'static str> {
    TABLE.core_crates()
}

/// The engines, in the table's order. A change to one of these brings a
/// change to its vectors.
pub fn engines() -> impl Iterator<Item = &'static str> {
    COMPONENTS
        .iter()
        .filter(|component| component.layer == Layer::Engines)
        .map(|component| component.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_are_ordered_as_spec_2_2_orders_them() {
        assert!(Layer::Base < Layer::Values);
        assert!(Layer::Values < Layer::Engines);
        assert!(Layer::Engines < Layer::Edges);
        assert!(Layer::Edges < Layer::Proof);
        assert!(Layer::Proof < Layer::Umbrella);
        assert!(Layer::Umbrella < Layer::Bindings);
        assert!(Layer::Bindings < Layer::Harnesses);
    }

    #[test]
    fn the_core_crates_are_every_component_but_the_adapters_and_the_tooling() {
        let core: Vec<&str> = core_crates().collect();
        assert_eq!(core.len(), 45);
        assert!(core.contains(&"lunarlight-egress"));
        assert!(
            !core
                .iter()
                .any(|name| name.starts_with("lunarlight-egress-"))
        );
        assert!(!core.contains(&"lunarlight-arch"));
    }

    #[test]
    fn the_engines_are_the_crates_of_layer_two() {
        let engines: Vec<&str> = engines().collect();
        assert_eq!(
            engines,
            [
                "lunarlight-redact",
                "lunarlight-webhook",
                "lunarlight-statement",
                "lunarlight-messageformat",
                "lunarlight-facts",
                "lunarlight-markdown",
                "lunarlight-aws",
                "lunarlight-feed",
                "lunarlight-signature",
                "lunarlight-oauth",
                "lunarlight-codeowners",
                "lunarlight-hls",
                "lunarlight-ci",
                "lunarlight-oci",
                "lunarlight-mail",
                "lunarlight-gateway",
                "lunarlight-forge",
                "lunarlight-config"
            ]
        );
    }

    #[test]
    fn a_clippy_toml_of_its_own_is_for_the_adapters_the_tooling_two_ports_and_the_golden_files() {
        let own: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.bans == Bans::Own)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            own,
            [
                "lunarlight-egress-reqwest",
                "lunarlight-egress-fetch",
                "lunarlight-egress-spin",
                "lunarlight-store-d1",
                "lunarlight-store-deno-kv",
                "lunarlight-store-durable-object",
                "lunarlight-store-dynamodb",
                "lunarlight-store-postgres",
                "lunarlight-store-spin",
                "lunarlight-store-sqlite",
                "lunarlight-store-fastly-kv",
                "lunarlight-files-std",
                "lunarlight-arch",
            ]
        );
        let lifting: Vec<(&str, usize)> = COMPONENTS
            .iter()
            .filter_map(|component| match component.bans {
                Bans::Lifts(lifted) => Some((component.name, lifted.len())),
                Bans::Workspace | Bans::Own => None,
            })
            .collect();
        assert_eq!(
            lifting,
            [
                ("lunarlight-secret", 2),
                ("lunarlight-clock", 1),
                ("lunarlight-testkit", 5)
            ],
            "rand asks the host through getrandom, which no ban names"
        );
    }

    /// The rows are built when the crate is compiled, so the three makers
    /// are run here once more, where a wrong default can be seen.
    #[test]
    fn each_maker_fills_a_row_with_its_role_and_its_defaults() {
        let row = std::hint::black_box(core)("a", Layer::Values);
        assert_eq!(row.name, "a");
        assert_eq!(row.layer, Layer::Values);
        assert_eq!(row.role, Role::Core);
        assert_eq!(row.siblings.len(), 0);
        assert!(!row.unsafe_allowed);
        assert_eq!(row.bans, Bans::Workspace);

        let row = std::hint::black_box(ambient)("b", Layer::Base, &["std::fs::read"]);
        assert_eq!(
            row,
            Component {
                bans: Bans::Lifts(&["std::fs::read"]),
                ..core("b", Layer::Base)
            }
        );

        let row = std::hint::black_box(adapter)("c", Layer::Edges, "d");
        assert_eq!(row.name, "c");
        assert_eq!(row.layer, Layer::Edges);
        assert_eq!(row.role, Role::Adapter { of: "d" });
        assert_eq!(row.siblings.len(), 0);
        assert!(!row.unsafe_allowed);
        assert_eq!(row.bans, Bans::Own);
        assert!(!row.stops_allowed);

        let row = std::hint::black_box(harness)("e");
        assert_eq!(row, Row::new("e", Layer::Harnesses, Role::Host));
    }

    /// The rules know the tooling by its role, and SPEC 2.2 by its place
    /// outside the layers: the two say the same.
    #[test]
    fn the_tooling_and_only_the_tooling_is_outside_the_layers() {
        for component in COMPONENTS {
            assert_eq!(
                component.role == Role::Tooling,
                component.layer == Layer::Tooling,
                "{}",
                component.name
            );
        }
        let hosts: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.role == Role::Host)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            hosts,
            [
                "lunarlight-php",
                "lunarlight-bridge",
                "lunarlight-wasm",
                "lunarlight",
                "lunarlight-fuzz",
                "lunarlight-problem-probe",
                "lunarlight-redact-probe",
            ],
            "every other crate that is not core adapts a component"
        );
        let by_hand: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.readme_by_hand)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            by_hand,
            ["lunarlight-php", "lunarlight-wasm", "lunarlight-arch"],
            "every other crate's README is its crate doc"
        );
        let stopping: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.stops_allowed)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            stopping,
            ["lunarlight-fuzz"],
            "a fuzz target reports a fault by reaching a panic, and nothing else may"
        );
        let unsafe_allowed: Vec<&str> = COMPONENTS
            .iter()
            .filter(|component| component.unsafe_allowed)
            .map(|component| component.name)
            .collect();
        assert_eq!(
            unsafe_allowed,
            ["lunarlight-php"],
            "SPEC 2.1 allows `unsafe` in the PHP extension alone"
        );
        assert!(
            COMPONENTS
                .iter()
                .filter(|component| component.layer >= Layer::Umbrella)
                .all(|component| component.role != Role::Core),
            "the umbrella reaches what its adapters do, a binding is glue to its host and a harness is a program, none of them a core crate"
        );
    }

    #[test]
    fn the_table_names_the_fakes_problem_and_the_runtimes() {
        assert_eq!(TABLE.rows, COMPONENTS);
        assert_eq!(TABLE.workspaces, WORKSPACES);
        assert!(WORKSPACES.contains(&"fuzz"));
        assert!(WORKSPACES.is_sorted_by(|one, next| one < next));
        assert_eq!(TABLE.file, "crates/lunarlight-arch/src/table.rs");
        assert_eq!(TABLE.prefix, "lunarlight-");
        assert_eq!(TABLE.dev_only, [TESTKIT]);
        assert_eq!(TABLE.tested_with, [TESTKIT, CASSETTE]);
        assert_eq!(TABLE.optional_only, [PROBLEM]);
        let runtimes: Vec<&str> = TABLE.runtimes.iter().map(|reach| reach.name).collect();
        assert_eq!(
            runtimes,
            [
                "tokio",
                "async-std",
                "smol",
                "actix-rt",
                "glommio",
                "async-executor",
                "async-global-executor",
                "futures-executor",
                "async-io",
                "mio",
                "async-trait",
                "reqwest",
                "hyper",
            ]
        );
        for reach in TABLE.runtimes {
            assert!(
                !reach.what.is_empty(),
                "{} is not said to be anything",
                reach.name
            );
        }
        assert_eq!(TABLE.refused, []);
        assert_eq!(
            component("lunarlight-http").map(|row| row.siblings),
            Some(&[PROBLEM][..])
        );
        assert_eq!(
            component(UMBRELLA).map(|row| row.layer),
            Some(Layer::Umbrella)
        );
        assert_eq!(component("lunarlight-umbrella"), None);
    }

    /// A layer the list leaves out is held to no list, so a new layer of
    /// core crates would be free to name anything.
    #[test]
    fn every_layer_with_a_core_crate_lists_its_outside_crates_once_and_in_order() {
        assert_eq!(TABLE.allows, ALLOWS);
        for component in COMPONENTS.iter().filter(|row| row.role == Role::Core) {
            let lists = ALLOWS
                .iter()
                .filter(|allows| allows.layer == component.layer);
            assert_eq!(lists.count(), 1, "{}", component.name);
        }
        for allows in ALLOWS {
            assert!(
                allows.outside.is_sorted_by(|one, next| one < next),
                "{:?} is not in order, or names a crate twice",
                allows.layer
            );
            for name in allows.outside {
                assert_eq!(component(name), None, "{name} is a row of the table");
                assert!(
                    !RUNTIMES.iter().any(|reach| reach.name == *name),
                    "{name} is a runtime"
                );
            }
        }
    }

    #[test]
    fn no_crate_is_listed_twice() {
        for component in COMPONENTS {
            let rows = COMPONENTS
                .iter()
                .filter(|other| other.name == component.name);
            assert_eq!(
                rows.count(),
                1,
                "{} is listed more than once",
                component.name
            );
        }
    }

    #[test]
    fn every_sibling_and_adapted_component_is_a_row_of_the_same_layer() {
        for component in COMPONENTS {
            let adapted = match component.role {
                Role::Adapter { of } => Some(of),
                Role::Core | Role::Host | Role::Tooling => None,
            };
            for name in component.siblings.iter().copied().chain(adapted) {
                let other = super::component(name).expect("a named crate is in the table");
                assert_eq!(other.layer, component.layer, "{name} is not a sibling");
            }
        }
    }

    #[test]
    fn the_umbrella_and_the_bindings_carry_components_with_a_feature_per_layer() {
        let names: Vec<(&str, bool)> = CARRIERS
            .crates
            .iter()
            .map(|carrier| (carrier.name, carrier.whole))
            .collect();
        assert_eq!(
            names,
            [
                ("lunarlight", true),
                ("lunarlight-php", false),
                ("lunarlight-bridge", false),
                ("lunarlight-wasm", false)
            ]
        );
        assert_eq!(CARRIERS.layers, LAYER_FEATURES);
        let layers: Vec<Layer> = LAYER_FEATURES.iter().map(|(layer, _)| *layer).collect();
        assert_eq!(
            layers,
            [
                Layer::Base,
                Layer::Values,
                Layer::Engines,
                Layer::Edges,
                Layer::Proof
            ],
            "every layer of components, and only those"
        );
        assert_eq!(CARRIERS.across, ["js", "problem"]);
    }
}
