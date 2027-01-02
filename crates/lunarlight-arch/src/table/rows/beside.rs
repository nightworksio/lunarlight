//! The rows of what stands above the components and Moth: the bindings, the
//! umbrella, the harnesses and the tools.

use crate::layout::{Bans, Readme, Role, Row};
use crate::table::{BRIDGE, Component, Layer, UMBRELLA, at, harness, lifted};

/// Every binding, the umbrella, every harness and every tool.
pub(super) const BESIDE: &[Component] = &[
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
        // The debug-only functions PHP's tests call to see a panic caught.
        stops_in: &["src/fault/entries.rs"],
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
    // macros write what they need. Its README is its crate doc, and its
    // suite is Python's, which a test of its own starts a Python for.
    Component {
        rank: 1,
        bans: Bans::Lifts(&["std::process::Command"]),
        ..Row::new("lunarlight-python", Layer::Bindings, Role::Host)
    },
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
    // That component, built: the export of the world `lunarlight-wit`
    // implements, a crate a rank above it. The third crate that may hold
    // `unsafe` (SPEC 2.1, principle 6), in the code that exports the world
    // and nowhere else. Its README is its crate doc.
    Component {
        rank: 2,
        unsafe_allowed: true,
        ..Row::new("lunarlight-wit-component", Layer::Bindings, Role::Host)
    },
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
        // through `catalog`, and it reads a manifest through `toml`, as the
        // TOML it is whichever way it is written.
        siblings: &["lunarlight-catalog", "lunarlight-toml"],
        bans: Bans::Own,
        readme: Readme::ByHand,
        ..Row::new("lunarlight-arch", Layer::Tooling, Role::Tooling)
    },
];
