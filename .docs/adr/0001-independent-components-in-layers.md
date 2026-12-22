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
   | L0 base | `secret`, `clock`, `rand`, `lines`, `glob`, `port`, `shown`, `backoff`, `named`, `ip`, `cbor`, `units`, `slack`, `bytes`, `calendar`, `idna`, `encoding`, `unicode`, `lock` |
   | L1 values | `http`, `socket`, `problem`, `locale`, `xml`, `json`, `yaml`, `sse`, `version`, `codegen`, `schedule`, `csv`, `ident`, `gitconfig`, `tar`, `gzip`, `schema`, `url`, `merge`, `directive`; `crypto`, and its adapters `crypto-rustcrypto` and `crypto-native` |
   | L2 engines | `redact`, `webhook`, `statement`, `messageformat`, `facts`, `markdown`, `aws`, and its adapter `aws-lambda`; `feed`, `signature`, `oauth`, `codeowners`, `hls`, `ci`, `oci`, `mail`, `gateway`, `forge`, `config`, `llm`, `token`, `webpush`, `ical`, `webauthn`, `registry`, `crawl`, `jsonld` |
   | L3 edges | `egress`, and its adapters `egress-reqwest`, `egress-tokio`, `egress-fetch`, `egress-spin`, `egress-workers`, `egress-fastly`; `native`, what the native adapters share; `pace`; `store`, and its adapters `store-js`, `store-postgres-dialect`, `store-sqlite-dialect` and `store-<backend>`, `store-fastly-kv` among them; `files`, and its adapter `files-std`; `activitypub`; `chat` |
   | L4 proof | `testkit`, `cassette`, `doctor` |

   Above the five stand Moth's three layers, its core `moth`, its feature
   crates and its hosts: a framework built over the components, which no
   crate of the kit names ([ADR-0012](0012-moth-a-framework-above-the-kit.md)).
   Above Moth, from the bottom up, stand:

   - the `lunarlight` crate, which names none of Moth's crates all the same;
   - the bindings (`bindings/php`, `bindings/bridge`, `bindings/c`,
     `bindings/python`, `bindings/wasm`);
   - the harnesses, the programs that run the components to prove them:
     the fuzz targets and the Rust probes of the TypeScript packages' tests;
   - the tools, programs made of components that a project building on
     Lunarlight runs (`check`).

3. **Twelve edges that are not downward are allowed, and each is listed,**
   in the order SPEC 2.2 numbers them:
   - An adapter names the component it adapts, in its own layer. The
     adapter exists to keep a runtime, or a library that does not build
     everywhere, out of that component. The backends behind a JavaScript
     binding name `store-js`, the glue they share; the backends over
     SQLite and over Postgres name `store-sqlite-dialect` and
     `store-postgres-dialect`, what the backends over each share;
     `egress-reqwest`,
     `egress-tokio` and `store-postgres` name `native`, what the native
     adapters share; `crypto-native` names `crypto-rustcrypto` for what
     neither of its libraries carries out; and `crypto` names
     `crypto-rustcrypto` as a dev-dependency, to answer its vectors. No
     core crate names an adapter but as a dev-dependency, unless its row in
     the table lists it.
   - `http`, `socket`, `locale`, `xml`, `json`, `yaml`, `sse`, `version`,
     `schedule`, `csv`, `ident`, `gitconfig`, `tar`, `gzip`, `schema`,
     `merge` and `crypto` name `problem`, in their own layer, behind their
     `problem` feature.
   - `secret`, `clock` and `rand` may name `port`, in their own layer, to
     write their ports: `port` names nothing, so no circle can close
     through it.
   - Any component names `testkit` and `cassette` as dev-dependencies, and
     the fuzz harness names `testkit` as a dependency of its own. A fake of
     a port is how the crate that declares the port tests itself, a
     recording is how a flow is replayed, and a dev-dependency is not part
     of the crate it tests. `testkit` is never any other kind of
     dependency, and `cassette` as any other kind keeps to its layer.
   - `shown` names `lines`, in its own layer, for where a line ends:
     `lines` names nothing either.
   - `units` names `named`, in its own layer, to find a unit by its
     symbol: `named` names nothing either.
   - `socket` and `sse` name `http`, in their own layer, for how a request
     goes unanswered, a host name's grammar and a request's headers:
     `http` names no component of its layer but `problem`, which names
     none.
   - `native` names `egress`, in its own layer, behind its `policy`
     feature, to read the TLS a policy asks for and to be the policy's
     resolver: `egress` names no adapter and nothing that names `native`.
   - `schema` names `json` and `http`, in its own layer, to read every
     document through `json` and to resolve a `$ref` as `http` resolves a
     reference: neither names a component of its layer but `problem`.
   - `codegen` names `schema`, in its own layer, to write a client's types
     from the model `schema` reads a schema into: `schema` names `json`,
     `http` and `problem`, none of which names `codegen`.
   - `trace` names `http` and `json`, in its own layer, to send an export
     as a request and to write OTLP's JSON as `json` does: neither names a
     component of its layer but `problem`.
   - `idna` and `secret` name `unicode`, in their own layer: `idna` for
     what IDNA asks of each character and for UTS #46's mapping, `secret`
     for the classes a word is read by. `unicode` names nothing either.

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
   | L0 | `base16ct`, `base64`, `getrandom`, `jiff`, `js-sys`, `serde`, `unicode-segmentation`, `zeroize` |
   | L1 | `argon2`, `base64`, `blowfish`, `http`, `jiff`, `pbkdf2`, `quick-xml`, `saphyr-parser`, `serde`, `serde_json`, `sha1`, `sha2`, `zeroize` |
   | L2 | `aho-corasick`, `ed25519-compact`, `fixed_decimal`, `hmac`, `icu_calendar`, `icu_datetime`, `icu_decimal`, `icu_list`, `icu_locale_core`, `icu_normalizer`, `jiff`, `markdown`, `oxc_allocator`, `oxc_ast`, `oxc_ast_visit`, `oxc_parser`, `oxc_span`, `oxc_str`, `php-ast`, `php-lexer`, `php-rs-parser`, `proc-macro2`, `regex`, `serde`, `serde_json`, `sha1`, `sha2`, `syn`, `toml`, `unicode-segmentation`, `url`, `zeroize` |
   | L3 | `jiff`, `serde_json`, `unicode-segmentation`, `url` |
   | L4 | `aho-corasick`, `jiff`, `serde`, `serde_json` |

   A row may keep a list of its own, which holds its crate whatever its
   role and stands in place of its layer's: every crate of Moth keeps one,
   and so do the adapters `aws-lambda` and `egress-fastly`.
   Any other adapter, a binding, a harness and the tooling reach outside by
   their purpose, and are held to no list.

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
