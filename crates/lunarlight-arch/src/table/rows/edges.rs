//! The rows of the edges: the ports a component reaches the world by, and their
//! adapters and backends.

use crate::layout::{Bans, Role, Row};
use crate::table::{
    Component, Layer, STORE_JS, STORE_POSTGRES_DIALECT, STORE_SQLITE_DIALECT, adapter, at, backend,
    core,
};

/// Every crate of the edges.
pub(super) const EDGES: &[Component] = &[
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
        adapter("lunarlight-egress-wasi", Layer::Edges, "lunarlight-egress"),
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
    // which `trace` sends what it writes for gRPC. It is the runtime adapter
    // of `trace`, in a layer below, which sends through the port and is not
    // named. Its TLS is `native`'s, which every native adapter shares, a
    // rank below it.
    at(
        2,
        Row::new(
            "lunarlight-trace-grpc",
            Layer::Edges,
            Role::Adapter {
                of: "lunarlight-trace",
            },
        ),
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
    // A future run by its own request among the others of an isolate of
    // Workers, for whoever waits there on `lock`, `pace`, `cache` or
    // `oauth`'s keys. It reaches the runtime's promises, and its timer by
    // `egress-fetch`, a rank below it, so it is a host's and no core crate's,
    // and it adapts no component.
    at(2, Row::new("lunarlight-apart", Layer::Edges, Role::Host)),
    // A program that is a server of the Model Context Protocol: `mcp`'s
    // session, in a layer below, served on the program's own streams until
    // `stop-tokio`, a rank below, says to stop. It takes the streams for
    // itself over tokio, so it is the runtime adapter of `mcp`.
    at(
        1,
        adapter("lunarlight-mcp-tokio", Layer::Edges, "lunarlight-mcp"),
    ),
    // A page of this machine's own opened in the person's browser by the
    // platform's opener. It starts a process, so it is a host's and no core
    // crate's, and adapts no component: it reads the page's address by
    // `url`, in a layer below.
    Component {
        bans: Bans::Own,
        ..Row::new("lunarlight-open", Layer::Edges, Role::Host)
    },
    // Questions asked at a terminal, and a secret typed with its echo off.
    // A terminal is the operating system's, so it is a host's and no core
    // crate's, and adapts no component: what is typed is kept as `secret`
    // keeps it and a question shown as `shown` writes text, in a layer below.
    // It reaches nothing the workspace bans.
    Row::new("lunarlight-prompt", Layer::Edges, Role::Host),
    core("lunarlight-pace", Layer::Edges),
    core("lunarlight-store", Layer::Edges),
    // A value kept for a time over any store: it keeps its entries through
    // `store`'s `Kv` and takes turns by its lease, a rank below it.
    at(1, core("lunarlight-cache", Layer::Edges)),
    // Who did what to what, and when: it keeps each entry through `store`'s
    // `Kv`, a rank below it, and names no request and no application.
    at(1, core("lunarlight-audit", Layer::Edges)),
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
    // neither builds neither. Each reaches no runtime and nothing the
    // workspace bans, so each is a backend, and stands a rank above
    // `store`, whose port it reads for.
    at(
        1,
        backend(STORE_POSTGRES_DIALECT, Layer::Edges, "lunarlight-store"),
    ),
    at(
        1,
        backend(STORE_SQLITE_DIALECT, Layer::Edges, "lunarlight-store"),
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
    // A table of DynamoDB's, through `aws`'s signatures over any client: a
    // backend, held to every rule of a core crate. Its test reaches a local
    // DynamoDB that the environment names, so it carries a `clippy.toml` of
    // its own.
    Component {
        rank: 1,
        bans: Bans::Own,
        ..backend(
            "lunarlight-store-dynamodb",
            Layer::Edges,
            "lunarlight-store",
        )
    },
    // A branch on GitHub, GitLab or Forgejo, written through `forge`'s
    // requests, each file stamped so its compare-and-set holds: a backend
    // over any client.
    at(
        1,
        backend("lunarlight-store-forge", Layer::Edges, "lunarlight-store"),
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
    // its API, through `aws`'s requests over any client: a backend.
    at(
        1,
        backend("lunarlight-files-s3", Layer::Edges, "lunarlight-files"),
    ),
    // The files port kept in a Cloudflare R2 bucket, through the binding a
    // Worker has to it.
    at(
        1,
        adapter("lunarlight-files-r2", Layer::Edges, "lunarlight-files"),
    ),
    // The files port kept on one branch of a repository on a forge, through
    // `forge`'s requests over any client: a backend.
    at(
        1,
        backend("lunarlight-files-forge", Layer::Edges, "lunarlight-files"),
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
    // values or kept in a table of its SQL. Its tests run over SQLite and
    // Spin's key-value store, through `store-sqlite` and `store-spin`, which
    // its rank is not counted from.
    Component {
        rank: 1,
        tested_over: &["lunarlight-store-sqlite", "lunarlight-store-spin"],
        ..core("lunarlight-queue", Layer::Edges)
    },
    // Statements written by hand over `store`'s SQL port, with typed values
    // and rows, pages written through `serde`, and migrations run once under
    // its lease. Its tests run over SQLite, through `store-sqlite`, which
    // its rank is not counted from.
    Component {
        rank: 1,
        tested_over: &["lunarlight-store-sqlite"],
        ..core("lunarlight-sql", Layer::Edges)
    },
    // Which run of a scheduled job is due, and which of the processes that
    // share a database runs it: a table of `store`'s SQL, read by the
    // instants of `schedule`'s. Its tests run over SQLite, through
    // `store-sqlite`, which its rank is not counted from.
    Component {
        rank: 1,
        tested_over: &["lunarlight-store-sqlite"],
        ..core("lunarlight-ledger", Layer::Edges)
    },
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
    // The targets of a TUF repository, each file asked for through `http`
    // and held to its signatures, and the last that was trusted kept in
    // `store`'s keys and values, which is what tells an older one.
    at(1, core("lunarlight-tuf", Layer::Edges)),
    // The webhooks an application sends: signed by `webhook`, sent through
    // `egress`, each subscriber's waiting in a queue of `queue`'s table,
    // which it stands a rank above. Its tests run over SQLite, through
    // `store-sqlite`, which its rank is not counted from.
    Component {
        rank: 2,
        tested_over: &["lunarlight-store-sqlite"],
        ..core("lunarlight-webhook-sender", Layer::Edges)
    },
];
