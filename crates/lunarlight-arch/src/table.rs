//! The one table that places every crate of Lunarlight's workspace.
//!
//! The rules read their facts about this workspace from [`TABLE`]: which
//! layer a crate is in and its rank within it, whether it is a core crate,
//! a backend or a runtime adapter, which crates of its own layer it may
//! name whatever their rank, which adapters and backends a core crate may
//! name for more than its tests, whether it may hold `unsafe`, which of the
//! workspace's bans on ambient I/O it is under, what no core crate may
//! reach, and what the core crates of a layer may name from outside. A
//! package that adds or moves a crate changes a row of [`COMPONENTS`] and
//! nothing else. SPEC 2.2 is the prose form of this table, and the two
//! change together.

use crate::layout::{Allows, Bans, Reach, Role, Row, Table};
use crate::spec::{Binding, Language, Overview, Part, Says, Spec};
use crate::twins::Packages;
use crate::umbrella::{Carrier, Carriers};

mod lifted;
mod rows;

/// The layers of SPEC 2.2, lowest first.
///
/// The order of the variants is the order of the layers: a crate may name a
/// crate whose layer compares as less than its own, and a crate of its own
/// layer whose rank is lower than its own. Which components exist
/// in another language is SPEC 2.3's table, which the `spec` rules hold to
/// the packages and the bindings, and is said there alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// L0: `glob`, `port`, `backoff`, `named`, `number`, `ip`, `cbor`,
    /// `bytes`, `calendar`, `unicode`, `encoding`, `lock`, `said` and
    /// `textmark`, which name nothing; a rank above them `withheld`, `clock`,
    /// `lines`, `units`, `idna` and `forges`; and above those
    /// `secret`, `rand` and `shown`.
    Base,
    /// L1: `problem`, `directive` and `vendors`, which name none of the
    /// layer; a rank above them `http`, `locale`, `xml`, `json`, `yaml`, `toml`,
    /// `version`, `schedule`, `csv`, `ident`, `gitconfig`, `re2`, `tar`,
    /// `gzip`, `url`, `merge` and `settings`; above those `socket`, `sse`,
    /// `schema`, `exposition`, `wrangler`, `cloudevents` and `crypto`, which
    /// reads JSON through `json`; above those `codegen`, `trace` and
    /// `crypto-rustcrypto`, the adapter of `crypto`; and above those `typed`,
    /// `log` and the adapters `crypto-native` and `crypto-webcrypto`.
    Values,
    /// L2: `slack`, `redact`, `openid`, `statement`, `messageformat`,
    /// `facts`, `markdown`, `aws`, `feed`, `signature`, `oauth`,
    /// `codeowners`, `hls`, `ci`, `oci`, `sigstore`, `forge`,
    /// `config`, `token`, `webpush`, `ical`, `webauthn`, `session`, `registry`,
    /// `crawl`, `jsonld`, `translate`, `mcp`, `browser`, `prose`,
    /// `spa`, `client`, `shortcuts`, `parts` and `promql`, which name no
    /// engine; a rank above them `webhook`, over `openid`, `gateway`,
    /// `activitypub`, `catalog`, `contract`, `mail` and `llm`, which name
    /// `aws`, `aws-lambda`, the backend of `aws`, and `dom`, the adapter of
    /// `shortcuts`; and above those `chat`, `llm-workers` and `llm-spin`, the
    /// adapters of `llm`, and `leptos`, the adapter of `dom`. These are the
    /// engines, and they answer the shared vectors.
    Engines,
    /// L3: `egress`, `pace`, `store`, `files`, and two that name none of
    /// them, `open`, which opens a page in the person's browser, and
    /// `stop-tokio`, the signals a process stops by; a rank above them
    /// `mcp-tokio`, a server of `mcp`'s on a program's own streams, over
    /// `stop-tokio`, `cache`, which keeps its values through `store`,
    /// `audit`, which keeps its log through `store`,
    /// `workflow`, over `pace` and `store`, `mailer`, over `pace`,
    /// `signin` and `tuf`, over `store`, `claim` and `daemon`, over
    /// `files`, `queue`, over `pace` and `store`, `sql` and `ledger`, over `store`,
    /// the runtime adapters of `egress`, `store` and `files`, the two crates of
    /// what the backends over one database share, and `native`, what the
    /// native adapters share; above those the adapters that name `native`
    /// or a database's crate, `store-js`, the glue of the backends behind a
    /// JavaScript binding, `trace-grpc`, the native client `trace` sends
    /// gRPC through, `apart`, a future run by its own request in an isolate
    /// of Workers, `signin-mailer`, over `signin` and `mailer`, and
    /// `webhook-sender`, over `queue`; and above those the three backends
    /// written with `store-js`. The tests of `queue`, `sql`,
    /// `ledger` and `webhook-sender` run over SQLite, which their ranks are
    /// not counted from.
    Edges,
    /// L4: `cassette` and `doctor`, which name none of the layer; and a
    /// rank above them `testkit`, which fakes `doctor`'s check.
    Proof,
    /// Above the five layers, Moth's core, `moth`: the router, an
    /// application's context and its extractors, the pipeline and the entry
    /// points (SPEC 2.4, ADR-0012). Moth is the framework built over the
    /// components, and no crate of the kit names a crate of it. It names
    /// the components and adapters of the five layers, and stands below the
    /// umbrella in this order so that it names neither the umbrella nor
    /// anything above it.
    Moth,
    /// Moth's feature crates, each a part an application may leave out:
    /// `moth-sql`, `moth-queue`, `moth-workflow`, `moth-webhook`,
    /// `moth-auth`, `moth-otel`, `moth-contract`, `moth-files`, `moth-spa`,
    /// `moth-locale`, `moth-mcp`; and a rank above them `moth-testkit`,
    /// Moth's test doubles, whose tests sign in through `moth-auth`. Each
    /// names `moth` and the components.
    MothFeatures,
    /// What the hosts of one runtime share, below them so that each stands
    /// on it and none names another: `moth-wasi-http`, what every host of
    /// `wasi:http` does alike, `moth-fetch-handler`, what every host over
    /// Fetch does alike, and `moth-hyper`, what every native host does
    /// alike. Each is a host crate, as it reaches the
    /// runtime's bindings as its hosts do, and names `moth`, the feature
    /// crates and the components. It names no host, and none names another.
    MothShared,
    /// Moth's host crates, the only crates of Moth that name a runtime:
    /// `moth-tokio`, `moth-fetch`, `moth-workers`, `moth-wasi`, `moth-spin`,
    /// `moth-fastly`, `moth-lambda`, `moth-azure`. Each names `moth`, the feature crates
    /// whose ports it gives, the shared crate of its runtime where there is
    /// one, and the kit's adapters for its host, and none names another.
    /// Beside them stands `moth-cli`, a tool that drives an application,
    /// which names the feature crates whose commands it runs and is a core
    /// crate, reaching no runtime.
    MothHosts,
    /// Moth's derives, `moth-derive`: the procedural macros that write an
    /// `impl` an application otherwise writes by hand, each against public
    /// API. It stands above every other crate of Moth, so that none of them
    /// names it, for its tests either: an application takes it or leaves
    /// it, and Moth is whole without it. It is no core crate, since a
    /// procedural macro is built for the machine that compiles and never
    /// for where an application runs.
    MothDerive,
    /// Above the five layers: the `lunarlight` crate, which re-exports
    /// every component behind a feature of its own (ADR-0011). It names
    /// every component and nothing else, and only a binding or a harness
    /// may name it. It is above Moth's layers in this order, and names none
    /// of Moth's crates all the same, as [`FRAMEWORK`] holds.
    Umbrella,
    /// Above the umbrella: the bindings that carry the engines to another
    /// language, `php` for PHP, `python` for Python, `c` for every language
    /// that calls a C function and `wasm` for JavaScript hosts, and
    /// `bridge`, the surface of JSON and bytes that a binding to any other
    /// language is a layer over. They may name any component and the
    /// umbrella, and no component names them; `bridge` names no binding,
    /// and each other binding stands a rank above it and names it.
    Bindings,
    /// Above the bindings: the programs that run the components to prove
    /// them, which are the fuzz targets and the probes that answer for Rust
    /// where another language's tests ask. They may name any component, and
    /// nothing names them.
    Harnesses,
    /// Above the harnesses: the programs a project that builds on Lunarlight
    /// runs, made of components. `check` is the quality baseline of its CI.
    /// They may name any component, and nothing names them.
    Tools,
    /// Outside the order: the tooling that checks the workspace. It names no
    /// component but `testkit` and `cassette`, what tests are written with,
    /// and `catalog`, which its tests hold every crate's messages through,
    /// as dev-dependencies, and no component names it.
    Tooling,
}

/// A row of Lunarlight's table: a component, or the tooling.
pub type Component = Row<Layer>;

const fn core(name: &'static str, layer: Layer) -> Component {
    Row::new(name, layer, Role::Core)
}

/// A core crate whose purpose includes a reach into the host that the
/// workspace's `clippy.toml` bans everywhere else. It carries a
/// `clippy.toml` of its own that repeats every ban but `lifted`: the
/// comment at the top of that file says why each is needed, and
/// `lunarlight-arch clippy --write` writes the rest.
const fn ambient(name: &'static str, layer: Layer, lifted: &'static [&'static str]) -> Component {
    Component {
        bans: Bans::Lifts(lifted),
        ..core(name, layer)
    }
}

/// A backend of `of`: a port of it carried out over other ports, held to
/// every rule of a core crate.
const fn backend(name: &'static str, layer: Layer, of: &'static str) -> Component {
    Row::new(name, layer, Role::Backend { of })
}

const fn adapter(name: &'static str, layer: Layer, of: &'static str) -> Component {
    Component {
        bans: Bans::Own,
        ..Row::new(name, layer, Role::Adapter { of })
    }
}

/// `row` at `rank` within its layer: the rank its crate's dependencies give
/// it, where that is not the lowest.
const fn at(rank: u8, row: Component) -> Component {
    Component { rank, ..row }
}

/// A program that runs the components to prove them.
const fn harness(name: &'static str) -> Component {
    Row::new(name, Layer::Harnesses, Role::Host)
}

/// Every crate of the root workspace and of each of [`WORKSPACES`]. A crate
/// that is not listed here fails the placement rule, and so does a row
/// whose crate no longer exists. The rows are written under `rows/`.
pub const COMPONENTS: &[Component] = rows::ROWS;

/// Moth's test doubles, which are only ever a dev-dependency, as
/// [`TESTKIT`] is.
pub const MOTH_TESTKIT: &str = "lunarlight-moth-testkit";

/// Moth's layers: the framework built over the components (ADR-0012). No
/// crate of the kit, binding, harness or tool names a crate of them, and
/// each of their crates keeps a list of the outside crates it may name in
/// its own row, so a host's runtime is its alone.
pub const FRAMEWORK: &[Layer] = &[
    Layer::Moth,
    Layer::MothFeatures,
    Layer::MothShared,
    Layer::MothHosts,
    Layer::MothDerive,
];

/// The target each of Moth's hosts runs on, by its crate, which the CI job
/// of the hosts builds it for: `host` is the machine's own, and a crate the
/// hosts of one runtime share is built for theirs. A host reaches its
/// runtime, so it is no core crate and no wasm32 build of those builds it;
/// each is built here for the one place it runs.
pub const TARGETS: &[(&str, &str)] = &[
    ("lunarlight-moth-wasi-http", "wasm32-wasip2"),
    ("lunarlight-moth-fetch-handler", "wasm32-unknown-unknown"),
    ("lunarlight-moth-hyper", "host"),
    ("lunarlight-moth-tokio", "host"),
    ("lunarlight-moth-fetch", "wasm32-unknown-unknown"),
    ("lunarlight-moth-workers", "wasm32-unknown-unknown"),
    ("lunarlight-moth-wasi", "wasm32-wasip2"),
    ("lunarlight-moth-spin", "wasm32-wasip2"),
    ("lunarlight-moth-fastly", "wasm32-wasip1"),
    ("lunarlight-moth-lambda", "host"),
    ("lunarlight-moth-azure", "host"),
];

/// The Cargo workspaces below the root's, each by its directory. The rules
/// read every one beside the root's, and a manifest with a `[workspace]`
/// table that is not listed here fails.
pub const WORKSPACES: &[&str] = &[
    "bindings/php",
    "bindings/python",
    "fuzz",
    "packages/ts/redact/test/rust/probe",
    "standalone/lunarlight-egress-fastly",
    "standalone/lunarlight-moth-fastly",
    "standalone/lunarlight-store-fastly-kv",
];

/// The workspaces of [`WORKSPACES`] under `standalone/`, each by the name
/// of its directory, in the list's order. Each asks a machine for what the
/// main workspace's gates do not, and all of them for the same: CI runs one
/// job of their gates for each (`standalone.sh`), and one of their mutants,
/// over this list. So a workspace listed here is gated, and nothing else
/// has to name it.
pub fn standalone() -> impl Iterator<Item = &'static str> {
    WORKSPACES
        .iter()
        .filter_map(|directory| directory.strip_prefix("standalone/"))
}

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
            name: "lunarlight-c",
            whole: false,
        },
        Carrier {
            name: "lunarlight-python",
            whole: false,
        },
        Carrier {
            name: "lunarlight-wasm",
            whole: false,
        },
    ],
    layers: LAYER_FEATURES,
    // `problem` converts the errors of every component that is on, `js`
    // reaches the JavaScript host in each that has the feature, and
    // `system` gives each that has it the host's own source behind its
    // port.
    across: &["js", PROBLEM_FEATURE, "system"],
    // Each reaches a runtime, or a C library that no wasm32 target has.
    native: &[
        "lunarlight-crypto-native",
        "lunarlight-egress-reqwest",
        "lunarlight-egress-tokio",
        "lunarlight-mcp-tokio",
        "lunarlight-store-postgres",
        "lunarlight-store-sqlite",
        "lunarlight-trace-grpc",
    ],
    // SHA-1 is broken for anything that must resist a collision; the crypto
    // crates keep it for the formats that still name it, behind a feature
    // that is off unless a build asks for it, and so does the umbrella.
    opt_in: &["sha1"],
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

/// The glue that the store backends over Postgres share.
const STORE_POSTGRES_DIALECT: &str = "lunarlight-store-postgres-dialect";

/// The glue that the store backends over SQLite share.
const STORE_SQLITE_DIALECT: &str = "lunarlight-store-sqlite-dialect";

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
/// tooling reach the outside by their purpose, and are held to no list; a
/// backend is held to its layer's, as a core crate is.
pub const ALLOWS: &[Allows<Layer>] = &[
    Allows {
        layer: Layer::Base,
        // The host's random bytes and its time, a secret wiped when it is
        // dropped, a value that serialises, and where a grapheme ends, for
        // `lines` to count a text's length as a reader sees characters.
        outside: &[
            // Hexadecimal read and written a digit in the same time whatever
            // it is, and base64 in each alphabet, which `encoding` writes
            // and reads for every component above it.
            "base16ct",
            "base64",
            "getrandom",
            "jiff",
            "js-sys",
            "serde",
            // Two values compared in time no optimisation shortens, which
            // `secret` does for every component above it.
            "subtle",
            "zeroize",
        ],
    },
    Allows {
        layer: Layer::Values,
        outside: &[
            // A password's hash, which `crypto` makes and checks behind its
            // `password` feature, as it computes a hash: Argon2id, bcrypt's
            // Blowfish and PBKDF2.
            "argon2",
            "blowfish",
            // HMAC over SHA-1 and SHA-2, which `crypto` computes in place
            // for a caller with no runtime to sign through.
            "hmac",
            // The `http` crate's request and response, which `http` hands
            // a server built on it through as, behind its `http` feature.
            "http",
            "jiff",
            "pbkdf2",
            "quick-xml",
            // YAML's syntax as events, beneath `yaml`, which reads what
            // they mean and bounds what they expand to.
            "saphyr-parser",
            "serde",
            "serde_json",
            // SHA-1 and SHA-2: a hash is the one primitive `crypto` computes
            // itself, as a digest that is kept needs the one answer every
            // library gives.
            "sha1",
            "sha2",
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
            "ed25519-compact",
            "fixed_decimal",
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
            "oxc_str",
            "php-ast",
            "php-lexer",
            "php-rs-parser",
            "proc-macro2",
            "regex",
            "serde",
            "serde_json",
            "syn",
            "zeroize",
        ],
    },
    Allows {
        layer: Layer::Edges,
        // `http` is the request `signin` reads a session from and the answer
        // it sets a cookie on, which every server in Rust speaks; `serde`
        // writes a page of `sql`'s rows as the body of an answer, and
        // `serde_json` reads and writes the requests and answers of
        // DynamoDB's API, for `store-dynamodb`.
        outside: &["http", "jiff", "serde", "serde_json"],
    },
    Allows {
        layer: Layer::Proof,
        outside: &[
            "aho-corasick",
            "jiff",
            "serde",
            "serde_json",
            // `wasi:http`'s response, which `testkit` answers the host
            // that serves a test component through, behind its `component`
            // feature and on wasm32-wasip2 alone.
            "wasip2",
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
    framework: FRAMEWORK,
    refused: &[],
    dev_only: &[TESTKIT, MOTH_TESTKIT],
    // A fuzz target is a test run as a program, so the fuzz workspace takes
    // testkit's fakes, `problem` and Moth, whose readers it runs, as
    // dependencies of its own (SPEC 2.2, exception 1).
    runs_fakes: &["lunarlight-fuzz"],
    tested_with: &[TESTKIT, CASSETTE],
    optional_only: &[PROBLEM],
    // Every crate is published from 0.1.0 (SPEC 1.5), but those whose own
    // manifest says `publish = false`.
    unpublished: false,
    // The placeholders of the other syntaxes catalogs write messages in are
    // the crate's alone, as is what Laravel's translator does with a plain
    // message: no binding or twin carries them. Nor does any carry the
    // drivers that hold a protocol over a connection port, which are shapes
    // of a Rust program, nor what a CI job's variables, workflow and results
    // service say. Reading, ordering and stepping versions are `version`'s,
    // beside a dependency bot's titles. A tunnel's proxy head, and a request
    // sent through `egress`'s policy to a client, are the crate's: every
    // twin judges a connection its host dials itself.
    // A WebSocket's session is for whoever writes its bytes, which no binding or
    // twin does.
    // The calendar's counts past the years a double counts exactly are the
    // crate's alone too: the TypeScript package refuses them, and the crate
    // counts them in an i64 until it saturates.
    crate_only: &[
        "calendar/civil/past-a-double",
        "calendar/days/past-a-double",
        "ci/action",
        "ci/job",
        "ci/results",
        "ci/uses",
        "ci/workflow",
        "egress/bound",
        "egress/cookies",
        "egress/deadline",
        "egress/request",
        "egress/tunnel",
        "gateway/driven",
        "mail/conversation",
        "messageformat/laravel",
        "messageformat/placeholder",
        "socket/session",
        "version/compare",
        "version/form",
        "version/mixed",
        "version/read",
    ],
    // What one carrier has no form of, which every other one answers. The
    // bridge's hosts dial and make their TLS themselves, its problem says no
    // message, and it carries the passkey ceremonies alone. PHP's
    // extension is asked a handshake where its own socket opens, holds no
    // buffer a caller lends, nor the lenient reader of base64, nor a
    // spelling of base64 or hexadecimal its `crypto` and `http` do not hand
    // on, its problem takes texts and says no message, and it writes a job's
    // log through `LogLine`, without the pieces of a line. No TypeScript
    // package carries the sealed box or a router's templates.
    passed_over: &[
        ("egress/pins", "BRIDGE"),
        ("egress/proxy", "BRIDGE"),
        ("problem/told", "BRIDGE"),
        ("webauthn/android-attest", "BRIDGE"),
        ("webauthn/app-attest", "BRIDGE"),
        ("webauthn/metadata", "BRIDGE"),
        ("webauthn/models", "BRIDGE"),
        ("ci/continuing", "PHP"),
        ("ci/inert", "PHP"),
        ("ci/inline", "PHP"),
        ("egress/handshake", "PHP"),
        ("encoding/base64/decode-into", "PHP"),
        ("encoding/base64/decode/bcrypt", "PHP"),
        ("encoding/base64/decode/unpadded", "PHP"),
        ("encoding/base64/decode/url-padded", "PHP"),
        ("encoding/base64/encode/bcrypt", "PHP"),
        ("encoding/base64/encode/unpadded", "PHP"),
        ("encoding/base64/encode/url-padded", "PHP"),
        ("encoding/base64/lenient", "PHP"),
        ("encoding/hex/decode/lower", "PHP"),
        ("encoding/hex/encode/upper", "PHP"),
        ("problem/told", "PHP"),
        ("crypto/box-open", "TS"),
        ("crypto/box-public", "TS"),
        ("crypto/box-seal", "TS"),
        ("http/template/fill", "TS"),
        ("http/template/match", "TS"),
    ],
};

/// The components that have a package in another language and whose crate
/// declares no public constant, so it writes no `tables.json` for the
/// package's tests to read. [`crate::twins`] names one that declares one.
///
/// `bytes` reads bytes within the bounds its caller hands it and names
/// none of its own, `clock` takes every wait and every instant from its
/// caller, and `said` holds what it is given.
pub const WITHOUT_TABLES: &[&str] = &["bytes", "clock", "said"];

/// Where each language has the packages that repeat a crate's constants,
/// and what its sources end in. PHP has no package of its own: its classes
/// are the extension's, which reads each constant from the crate.
pub const TWINS: &[Packages] = &[
    Packages {
        directory: "packages/ts",
        manifest: "package.json",
        extension: "ts",
    },
    // A Go package is a directory of the module with its doc.go, which
    // holds the package's comment.
    Packages {
        directory: "packages/go",
        manifest: "doc.go",
        extension: "go",
    },
    // A Swift module is a directory of the package with its Component.swift,
    // which names the component to the engine.
    Packages {
        directory: "packages/swift",
        manifest: "Component.swift",
        extension: "swift",
    },
    Packages {
        directory: "packages/jvm",
        manifest: "build.gradle",
        extension: "java",
    },
    Packages {
        directory: "packages/python",
        manifest: "pyproject.toml",
        extension: "py",
    },
];

/// The packages that are a layer over the engine and repeat no constant of
/// their crate: every bound is the engine's to hold and every default its
/// own to fill in, so there is nothing for a test to read from
/// `tables.json`. One that comes to repeat one reads it there, and leaves
/// this list.
pub const REPEATS_NONE: &[&str] = &[
    "packages/go/hls",
    "packages/go/locale",
    "packages/go/problem",
    "packages/go/schedule",
    "packages/go/session",
    "packages/go/statement",
    "packages/go/webauthn",
    "packages/swift/locale",
    "packages/swift/problem",
    "packages/swift/statement",
    "packages/jvm/http",
    "packages/jvm/locale",
    "packages/jvm/problem",
    "packages/jvm/statement",
    "packages/python/hls",
    "packages/python/locale",
    "packages/python/schedule",
    "packages/python/session",
    "packages/python/statement",
    "packages/python/webauthn",
];

/// Where SPEC.md and the files of its layers name the components, and the
/// words they say which have twins in. SPEC 2.2's diagram has a line for
/// each layer, a file in `.docs/spec/` describes the components of each of
/// the five, and SPEC 2.3's table says which have a package in TypeScript
/// and which the extension and the module carry.
pub const SPEC: Spec<Layer> = Spec {
    file: "SPEC.md",
    diagram: "### 2.2 ",
    bindings: "### 2.3 ",
    parts: &[
        Part {
            layer: Layer::Base,
            label: "L0 base",
            files: &[".docs/spec/l0.md", ".docs/spec/l0-text.md"],
        },
        Part {
            layer: Layer::Values,
            label: "L1 values",
            files: &[
                ".docs/spec/l1.md",
                ".docs/spec/l1-http.md",
                ".docs/spec/l1-formats.md",
                ".docs/spec/l1-schemas.md",
                ".docs/spec/l1-names.md",
                ".docs/spec/l1-archives.md",
                ".docs/spec/l1-crypto.md",
            ],
        },
        Part {
            layer: Layer::Engines,
            label: "L2 engines",
            files: &[
                ".docs/spec/l2.md",
                ".docs/spec/l2-services.md",
                ".docs/spec/l2-forge.md",
                ".docs/spec/l2-chat.md",
                ".docs/spec/l2-web.md",
                ".docs/spec/l2-cloud.md",
                ".docs/spec/l2-text.md",
                ".docs/spec/l2-signin.md",
                ".docs/spec/l2-app.md",
                ".docs/spec/l2-page.md",
                ".docs/spec/l2-metrics.md",
                ".docs/spec/l2-contract.md",
            ],
        },
        Part {
            layer: Layer::Edges,
            label: "L3 edges",
            files: &[
                ".docs/spec/l3.md",
                ".docs/spec/l3-storage.md",
                ".docs/spec/l3-files.md",
                ".docs/spec/l3-work.md",
                ".docs/spec/l3-signin.md",
            ],
        },
        Part {
            layer: Layer::Proof,
            label: "L4 proof",
            files: &[".docs/spec/l4.md"],
        },
        // Moth's crates are described together in `.docs/spec/moth.md`, by
        // what an application is made of rather than a section for each, so
        // no file is held to a heading for each of them.
        Part {
            layer: Layer::Moth,
            label: "moth core",
            files: &[],
        },
        Part {
            layer: Layer::MothFeatures,
            label: "moth features",
            files: &[],
        },
        Part {
            layer: Layer::MothShared,
            label: "moth shared",
            files: &[],
        },
        Part {
            layer: Layer::MothHosts,
            label: "moth hosts",
            files: &[],
        },
        Part {
            layer: Layer::MothDerive,
            label: "moth derive",
            files: &[],
        },
        Part {
            layer: Layer::Umbrella,
            label: "umbrella",
            files: &[],
        },
        Part {
            layer: Layer::Bindings,
            label: "bindings",
            files: &[],
        },
        Part {
            layer: Layer::Harnesses,
            label: "harnesses",
            files: &[],
        },
        Part {
            layer: Layer::Tools,
            label: "tools",
            files: &[],
        },
    ],
    languages: &[
        Language {
            word: "TS",
            column: "TypeScript",
            directory: "packages/ts",
            manifest: "package.json",
        },
        // A Go package is a directory of the module with its doc.go, which
        // holds the package's comment.
        Language {
            word: "Go",
            column: "Go",
            directory: "packages/go",
            manifest: "doc.go",
        },
        // A Swift module is a directory of the package with its
        // Component.swift, which says what it is and names the component to
        // the engine.
        Language {
            word: "Swift",
            column: "Swift",
            directory: "packages/swift",
            manifest: "Component.swift",
        },
        // A JVM package is a project of the one Gradle build, and Kotlin and
        // Android take the same one Java does.
        Language {
            word: "JVM",
            column: "JVM",
            directory: "packages/jvm",
            manifest: "build.gradle",
        },
    ],
    carriers: &[
        Binding {
            name: "lunarlight-php",
            word: "ext",
            column: "PHP (`ext-lunarlight`)",
        },
        Binding {
            name: "lunarlight-wasm",
            word: "wasm",
            column: "wasm module",
        },
        Binding {
            name: "lunarlight-c",
            word: "c",
            column: "C ABI",
        },
        Binding {
            name: "lunarlight-python",
            word: "python",
            column: "Python",
        },
    ],
    overview: Some(Overview {
        file: ".docs/components.md",
        layers: "## By layer",
        rows: &[
            Layer::Base,
            Layer::Values,
            Layer::Engines,
            Layer::Edges,
            Layer::Proof,
        ],
        languages: "## In PHP and TypeScript",
        columns: &[
            Says {
                column: "PHP",
                words: &[("extension", "ext")],
            },
            Says {
                column: "TypeScript",
                words: &[("package", "TS"), ("module", "wasm")],
            },
        ],
    }),
};

/// The row for `name`, if the table places it.
#[must_use]
pub fn component(name: &str) -> Option<&'static Component> {
    TABLE.row(name)
}

/// The core crates and the backends, in the table's order. These are the
/// crates the wasm32 builds compile and the no-runtime rule reads: every
/// component that is not a runtime adapter, and Moth's core and feature
/// crates and `moth-cli`.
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
mod tests;
