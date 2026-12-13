# ADR-0001: Independent components in layers, each naming only the layers below it

**Status:** Accepted
**Date:** 2026-12-04

## Context

A secret type, a scrubber, an egress check, a webhook verifier and a doctor
are needed in every project. Written per project, they follow slightly different
rules, and a fix in one never reaches the others (SPEC 1.3).

The obvious cure is one shared library, and the obvious shared library is a
framework: a crate everything depends on, which sets up a runtime, reads a
config file and hands out the pieces. Each project has its own
shape. One runs in a Worker with no filesystem. Another is PHP.
None of them could adopt a framework without being rebuilt around it, so a
framework would be one more copy that nobody uses.

What the projects can adopt is one piece at a time: the webhook verifier
this month, the redactor the next. That only works if taking one piece does
not bring the others with it.

## Decision

1. **A component is one crate, and an application takes the ones it
   needs.** Nothing is required, nothing is set up at startup, and no
   component decides how an application is shaped. Each crate is whole by
   itself: it builds, is tested and is taken without any other component
   than the ones below it that it names. The `lunarlight` crate re-exports
   the components behind a feature each, as a convenience over them and not
   as a requirement: it holds no code of its own, and a component is the
   same crate whether it is taken alone or through it
   ([ADR-0011](0011-everything-by-default-a-variant-on-request.md)).

2. **Components are ordered in five layers,** and a component may depend
   only on components in a lower layer:

   | Layer | Components |
   |-------|------------|
   | L0 base | `secret`, `clock`, `rand`, `lines`, `glob`, `port`, `shown`, `backoff`, `named`, `ip`, `cbor`, `units`, `bytes`, `calendar` |
   | L1 values | `http`, `problem`, `locale`, `xml`, `json`, `yaml`, `sse`, `version`, `codegen`, `schedule`, `csv`, `ident`, `gitconfig`; `crypto`, and its adapter `crypto-rustcrypto` |
   | L2 engines | `redact`, `webhook`, `statement`, `messageformat`, `facts`, `markdown`, `aws`, `feed`, `signature`, `oauth`, `codeowners`, `hls`, `ci`, `oci`, `mail`, `gateway`, `forge` |
   | L3 edges | `egress`, and its adapters `egress-reqwest`, `egress-fetch`, `egress-spin`; `pace`; `store`, and its adapters `store-js` and `store-<backend>`; `files`, and its adapter `files-std`; `activitypub` |
   | L4 proof | `testkit`, `cassette`, `doctor` |

   The `lunarlight` crate stands above all five, the bindings
   (`bindings/php`, `bindings/wasm`) above it, and above them the
   harnesses, the programs that run the components to prove them: the fuzz
   targets and the Rust probes of the TypeScript packages' tests.

3. **Six edges that are not downward are allowed, and each is listed:**
   - An adapter names the component it adapts, in its own layer. The
     adapter exists to keep a runtime, or a library that does not build
     everywhere, out of that component. The backends behind a JavaScript
     binding name `store-js`, the glue they share, and `crypto` names its
     adapter as a dev-dependency, to answer its vectors.
   - `http`, `locale`, `xml`, `json`, `yaml`, `sse`, `version`, `schedule` and
     `crypto` name `problem`, in their own layer, behind their `problem`
     feature.
   - `secret`, `clock` and `rand` may name `port`, in their own layer, to
     write their ports: `port` names nothing, so no circle can close
     through it.
   - `shown` names `lines`, in its own layer, for where a line ends:
     `lines` names nothing either.
   - `units` names `named`, in its own layer, to find a unit by its
     symbol: `named` names nothing either.
   - Any component names `testkit` and `cassette` as dev-dependencies. A
     fake of a port is how the crate that declares the port tests itself,
     a recording is how a flow is replayed, and a dev-dependency is not
     part of the crate it tests. `testkit` is never any other kind of
     dependency, and `cassette` as any other kind keeps to its layer.

4. **`problem` is always optional, and `testkit` is never shipped.** A
   dependency on `problem` sits behind a feature that is off by default. A
   dependency on `testkit` is a dev-dependency and nothing else.

5. **No runtime in a core crate.** Every component that is not an
   adapter builds for `wasm32-unknown-unknown` and `wasm32-wasip2`, and
   reaches none of thirteen crates through its normal dependencies: the
   async runtimes and what they are built from (`tokio`, `async-std`,
   `smol`, `actix-rt`, `glommio`, `async-executor`,
   `async-global-executor`, `async-io`, `mio`), `futures-executor`, whose
   `block_on` holds a thread, `async-trait`, and the HTTP stacks `reqwest`
   and `hyper`. None of them is there in a Worker or a Spin component.

6. **A core crate names an outside crate only from its layer's list.**
   Whoever takes a component takes what it names, so an outside crate
   joins a layer's list when a component of that layer needs it, and the
   list is where that is read. A core crate may name, as a normal or a
   build dependency:

   | Layer | Outside crates |
   |-------|----------------|
   | L0 | `getrandom`, `jiff`, `js-sys`, `serde`, `zeroize` |
   | L1 | `base64`, `jiff`, `quick-xml`, `saphyr-parser`, `serde`, `serde_json`, `zeroize` |
   | L2 | `aho-corasick`, `base16ct`, `base64`, `ed25519-compact`, `fixed_decimal`, `form_urlencoded`, `hmac`, `icu_calendar`, `icu_datetime`, `icu_decimal`, `icu_list`, `icu_locale_core`, `icu_normalizer`, `jiff`, `markdown`, `oxc_allocator`, `oxc_ast`, `oxc_ast_visit`, `oxc_parser`, `oxc_span`, `oxc_str`, `php-ast`, `php-lexer`, `php-rs-parser`, `proc-macro2`, `regex`, `serde`, `serde_json`, `sha1`, `sha2`, `syn`, `toml`, `unicode-segmentation`, `url`, `zeroize` |
   | L3 | `base16ct`, `jiff`, `serde_json`, `url` |
   | L4 | `aho-corasick`, `base64`, `form_urlencoded`, `jiff`, `serde`, `serde_json`, `sha2` |

   An adapter, a binding, a harness and the tooling reach outside by their
   purpose, and are held to no list.

7. **The rules are a test, not a convention.** `lunarlight-arch` reads
   `cargo metadata` and fails on any edge decisions 2 to 6 refuse. One table,
   `crates/lunarlight-arch/src/table.rs`, places every crate, and a crate
   that is not in it fails too.

## Alternatives

**One crate that holds every component, with a feature per component.** A
user would still take what they need, and there would be one version to
track. It lost because features are additive across a dependency graph: if
any crate in a build turns `egress` on, every crate gets it. Nothing would
stop `redact` from quietly using `http`, since both are in the same crate,
and independence would be a habit rather than a fact the compiler holds.
The `lunarlight` crate has a feature per component without this cost: it
holds no code, each component it names is a crate of its own, and the
compiler holds each one to what its own manifest names.

**Independent crates with no order.** Each crate would declare what it needs
and cargo would refuse a cycle. It lost because "no cycle" is a much weaker
promise than "you can take this alone". Without layers, `secret` could grow
a dependency on `http` for one helper, and every user of a secret type would
compile an HTTP model.

**Sideways edges allowed within a layer.** It lost because the engines are
the pieces most often taken alone. If `webhook` could name `redact`, a
Worker that only verifies signatures would ship a redactor. What two
components of a layer share belongs in a lower layer.

**No exception for adapters: put them in a layer of their own above
`egress`.** This would keep "lower only" free of exceptions. It lost because
`cassette` and `testkit` are above `egress` and must not be able to ship an
adapter and bring tokio into a test tool. The adapter is part of the `egress`
component, with the runtime split off, so it is placed there. `testkit` names
the SQLite store as a dev-dependency only, to prove its own SQL suite.

## Consequences

**A project takes one component and gets only what is below it.** `webhook`
can bring crates of the base and values layers, and never a redactor or an
HTTP client.

**A new crate is placed before it builds.** Adding one means adding a row to
the table, in the same commit.

**Shared code moves down, not sideways.** When two engines need the same
helper, it goes to a lower layer or is written twice. That is a cost, paid
on purpose.

**The conversion of an L0 error into a `Problem` lives in `problem`.**
`problem` depends on `secret`, so `secret` cannot depend on `problem`, even
optionally: cargo refuses the cycle. `problem` implements the conversion for
the errors of the layer below it. `http` and every higher component carry
their own behind their `problem` feature.

## Related

- [ADR-0002](0002-ports-return-send-futures.md): what "no runtime" means for a port
- [ADR-0011](0011-everything-by-default-a-variant-on-request.md): the
  `lunarlight` crate and the bindings, which carry every component by
  default
- SPEC 2.1 and 2.2, which this records
