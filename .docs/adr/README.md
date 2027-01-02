# Architecture Decision Records

An ADR records a decision where a reasonable engineer could have chosen
otherwise. It gives the alternatives and why they lost, so that revisiting
the decision starts from evidence rather than from scratch.
[SPEC.md](../../SPEC.md) says what Lunarlight is, and these say why it is
shaped that way.

## Rules

1. **An ADR states the decision as it stands.** Until the first release is
   tagged, a changed decision is written in place.
2. **The numbers run without gaps.** Until that release, an ADR that goes away
   takes its number with it, and the rest are renumbered.
3. **A commit that implements a decision names it** in its body, so the
   history on `main` carries the link.

## Index

| # | Decision | Status |
|---|----------|--------|
| [0001](0001-independent-components-in-layers.md) | Independent components in layers, each naming only what is placed below it | Accepted |
| [0002](0002-ports-return-send-futures.md) | Ports return `Send` futures, with no `async-trait` and a `Dyn` wrapper per port | Accepted |
| [0003](0003-one-answer-in-three-languages.md) | One answer in three languages, held by shared vectors, with Rust the engine wherever a binding loads | Accepted |
| [0004](0004-mit-or-apache-2.0.md) | Lunarlight is open source under MIT or Apache-2.0, as its user chooses | Accepted |
| [0005](0005-parsers-for-source-code-facts.md) | `php-rs-parser` reads PHP, `syn` reads Rust and oxc reads TypeScript | Accepted |
| [0006](0006-workspaces-of-their-own.md) | A crate that asks more of a machine than the others gets a Cargo workspace of its own | Accepted |
| [0007](0007-rust-only-components-and-twins.md) | A component reaches PHP and TypeScript only where an application in that language needs its answer | Accepted |
| [0008](0008-a-readers-error-is-a-kind-and-a-place.md) | A reader's error is a kind and a place, and never a part of what it read | Accepted |
| [0009](0009-the-cassette-format-is-frozen.md) | Version 1 of the cassette format is frozen, and gains only optional fields | Accepted |
| [0010](0010-the-architecture-rules-read-a-table.md) | The architecture rules are functions of a table the caller hands them | Accepted |
| [0011](0011-everything-by-default-a-variant-on-request.md) | Every build carries every component by default, and a variant of a few is one line | Accepted |
| [0012](0012-moth-a-framework-above-the-kit.md) | Moth is a framework above the kit, one application on any host, that no component names | Accepted |
| [0013](0013-a-blocking-websocket-in-the-extension.md) | The extension opens a blocking WebSocket through the egress policy, on a runtime of its own | Accepted |
| [0014](0014-the-release-train-is-a-kit-workflow.md) | The release train is a workflow of the kit, its owner's answers the defaults of its inputs | Accepted |
| [0015](0015-auth-in-the-module.md) | Sign-in runs through the module, and a package can refuse to answer without it | Accepted |
| [0016](0016-the-jvm-runs-the-engines-as-bytecode.md) | The JVM and Android run the engines as bytecode, and load nothing native | Accepted |
| [0017](0017-an-extension-calls-the-typed-crate.md) | An extension whose classes are the language's API calls each crate's typed API, and the bridge is for hosts that cannot | Accepted |
| [0018](0018-an-error-is-a-kind-and-a-message-with-an-id.md) | An error is a kind and a message with an id, and quotes no system's words unwithheld | Accepted |
| [0019](0019-a-bound-has-one-name-and-one-shape.md) | What a stranger sends is read within a bound, and a bound has one name and one shape | Accepted |
| [0020](0020-crypto-is-ports-and-the-library-is-the-hosts.md) | What needs a cryptographic library is a port, and what has one answer is computed in the core | Accepted |
| [0021](0021-the-bridge-is-json-bytes-and-handles.md) | Hosts that cannot call Rust share one surface of JSON, bytes and handles | Accepted |
