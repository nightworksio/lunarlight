//! The rows of Moth: its core, its features, its hosts and its derives.

use crate::layout::{Bans, Role, Row};
use crate::table::{Component, Layer, core};

/// Every crate of Moth.
pub(super) const MOTH: &[Component] = &[
    // Moth, the framework built over the components (ADR-0012): no crate
    // above names one of its crates, and each keeps the list of outside
    // crates it may name in its row, so that taking another is a change
    // to that row alone. Its core routes over the `http` crate's types, and
    // reads a JSON body into an application's types and writes an answer
    // from them through `serde` and `serde_json`.
    Component {
        outside: Some(&["http", "serde", "serde_json"]),
        // The handler the conformance suite asks to panic.
        stops_in: &["src/conformance/panicking.rs"],
        ..core("lunarlight-moth", Layer::Moth)
    },
    // Its feature crates, each a part an application may leave out, built
    // for both wasm32 targets with no runtime. Each is held to an empty
    // list until the box that builds it says what it takes: auth reads a
    // request's headers and writes its answer's in the `http` crate's
    // types, as the core does, and otel reads a request's `traceparent`
    // so, hands each attribute to the redactor as a `serde_json` value,
    // and reads a collector's answer as one; sql names the `http` crate's
    // status of an answer its remote route cannot send.
    Component {
        outside: Some(&["http"]),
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
        // `serde`'s bound is on the type a body is read as, which an
        // application derives it for.
        outside: Some(&["http", "serde"]),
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
    // Tools for assistants, each an `async fn` whose arguments are read
    // through `serde` as `mcp`'s `typed` reads them.
    Component {
        outside: Some(&["http", "serde"]),
        ..core("lunarlight-moth-mcp", Layer::MothFeatures)
    },
    // Moth's test doubles, as testkit's are the kit's: a session begun for
    // a test, the cookie of which it puts on a request in the `http`
    // crate's types. Only ever a dev-dependency. Its tests sign in through
    // `moth-auth`'s admission, a rank below it.
    Component {
        outside: Some(&["http"]),
        rank: 1,
        ..core("lunarlight-moth-testkit", Layer::MothFeatures)
    },
    // What every host of `wasi:http` does alike, below each of them so that
    // none names another: the incoming handler through `wasip2`, on
    // `wasm32-wasip2` alone, and a request and its answer in the `http`
    // crate's types. It reaches the runtime's bindings as its hosts do, so
    // it is a host crate, built for their target.
    Component {
        outside: Some(&["http", "wasip2"]),
        ..Row::new("lunarlight-moth-wasi-http", Layer::MothShared, Role::Host)
    },
    // What every host of Moth over Fetch does alike, below each of them so
    // that none names another: a `Request` read into the application and
    // its answer written back, through `web-sys`'s `Request`, `Response` and
    // streams on `wasm32-unknown-unknown` alone, and the ports JavaScript
    // hands in, through the kit's adapters of Fetch and of a Worker's
    // sockets. It reaches JavaScript through `wasm-bindgen` as its hosts do,
    // so it is a host crate, built for their target.
    Component {
        outside: Some(&[
            "http",
            "js-sys",
            "send_wrapper",
            "wasm-bindgen",
            "wasm-bindgen-futures",
            "web-sys",
        ]),
        ..Row::new(
            "lunarlight-moth-fetch-handler",
            Layer::MothShared,
            Role::Host,
        )
    },
    // What every native host does alike, below each of them so that none
    // names another: an application served by `hyper` over `tokio`, through
    // `hyper-util`'s bridge from tokio's connections and timer to hyper's,
    // its choice of HTTP/1.1 or HTTP/2 by a connection's first bytes, and
    // its stop that lets each connection finish; over `tokio-rustls` where
    // the process ends TLS itself; and its jobs, its queues' poll and its
    // lines. It reaches the runtime as its hosts do, so it is a host crate,
    // built for the machine's own target.
    Component {
        outside: Some(&["http", "hyper", "hyper-util", "tokio", "tokio-rustls"]),
        ..Row::new("lunarlight-moth-hyper", Layer::MothShared, Role::Host)
    },
    // Its hosts, the one kind of crate of Moth that names a runtime: each
    // turns its own request into an `http` crate `Request` and back, over
    // its host's own library. A native process is served over
    // `moth-hyper`, which every native host shares, and opens what its
    // application keeps on `tokio`'s threads; it may name the crates that
    // serving is written in, `http`, `hyper`, `hyper-util` and
    // `tokio-rustls`, as the hyper crate does.
    Component {
        outside: Some(&["http", "hyper", "hyper-util", "tokio", "tokio-rustls"]),
        ..Row::new("lunarlight-moth-tokio", Layer::MothHosts, Role::Host)
    },
    // One wasm module for every runtime of Fetch, Workers, Deno, Node and
    // Bun, over `moth-fetch-handler`, which every host over Fetch shares:
    // the functions the runtime calls take and answer `web-sys`'s `Request`
    // and `Response`, through `js-sys`, `wasm-bindgen` and its futures, and
    // `send_wrapper`'s claim that a value is used on the thread it was made
    // on. It names nothing of any one runtime's, so the module loads on each.
    Component {
        outside: Some(&[
            "js-sys",
            "send_wrapper",
            "wasm-bindgen",
            "wasm-bindgen-futures",
            "web-sys",
        ]),
        ..Row::new("lunarlight-moth-fetch", Layer::MothHosts, Role::Host)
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
    // A component of any host of `wasi:http`, through `wasip2`'s bindings of
    // its incoming handler and its environment, and nothing of a
    // platform's own. What it does with a request is `moth-wasi-http`'s.
    Component {
        outside: Some(&["wasip2"]),
        ..Row::new("lunarlight-moth-wasi", Layer::MothHosts, Role::Host)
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
    // The custom handler of an Azure Function app, a native process over
    // `moth-hyper` that the Functions host forwards to: `http` the
    // invocations it takes ahead of the application, `jiff` the instant a
    // timer was invoked at, `tokio` its listener. The route prefix that keeps
    // a client off its invocations may be a variable of the process, which it
    // reads, the ban it lifts.
    Component {
        bans: Bans::Lifts(&["std::env::vars_os"]),
        outside: Some(&["http", "jiff", "tokio"]),
        ..Row::new("lunarlight-moth-azure", Layer::MothHosts, Role::Host)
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
];
