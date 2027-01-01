# ADR-0001: Independent components in layers, each naming only what is placed below it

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

2. **Components are ordered in five layers, and by rank within a
   layer.** A component may depend only on components placed lower: in a
   lower layer, or in its own layer at a lower rank. SPEC 2.2 names every
   component at its rank.

   | Layer | Components, lowest rank first |
   |-------|------------|
   | L0 base | `port`, `backoff`, `named`, `number`, `bytes`, `calendar`, `unicode`, `encoding`, `lock`, `said`; then `withheld`, `clock`, `lines`, `units`, `idna`, `forges`, `glob`, `ip`, `cbor`, `textmark`; then `secret`, `rand`, `shown` |
   | L1 values | `problem`, `directive`, `vendors`; then `http`, `locale`, `xml`, `json`, `yaml`, `toml`, `version`, `schedule`, `csv`, `ident`, `gitconfig`, `re2`, `tar`, `gzip`, `url`, `merge`, `settings`; then `socket`, `sse`, `schema`, `exposition`, `crypto`, over `json`, and `wrangler`, over `toml` and `json`; then `codegen`, `trace`, and `crypto`'s adapter `crypto-rustcrypto`; then `cloudevents`, `typed`, `log`, and the adapters `crypto-native` and `crypto-webcrypto` |
   | L2 engines | `slack`, `redact`, `openid`, `statement`, `messageformat`, `facts`, `markdown`, `aws`, `feed`, `signature`, `oauth`, `codeowners`, `hls`, `ci`, `oci`, `sigstore`, `forge`, `config`, `token`, `webpush`, `ical`, `webauthn`, `session`, `registry`, `crawl`, `jsonld`, `translate`, `mcp`, `browser`, `prose`, `spa`, `client`, `shortcuts`, `parts`, `promql`; then `webhook`, over `openid`, `gateway`, `activitypub`, `catalog`, `contract`, `mail` and `llm`, over `aws`, `aws-lambda`, the backend of `aws`, and the adapter `dom`; then `chat`, and the adapters `llm-workers` and `llm-spin` over `llm` and `leptos` over `dom` |
   | L3 edges | `egress`, `pace`, `store`, `files`, `open`, which opens a page in the person's browser, `prompt`, questions asked at a terminal, and `stop-tokio`, the signals a process stops by; then `mcp-tokio`, the runtime adapter that serves `mcp` on a program's own streams, over `stop-tokio`, `cache` and `audit`, over `store`, `native`, what the native adapters share, `store-postgres-dialect` and `store-sqlite-dialect`, the backends that hold what the stores over one database share, the backends `store-dynamodb`, `store-forge`, `files-s3` and `files-forge`, `workflow`, `mailer`, `signin`, `tuf`, `claim`, a lock between processes over `files`, `daemon`, a program a machine keeps running, `queue`, `sql` and `ledger`, and the adapters that use none of the three; then the adapters that use one of them, `store-js`, the glue of the JavaScript backends, among them, `trace-grpc`, the runtime adapter `trace` sends gRPC through, `apart`, a future run by its own request in an isolate of Workers, `signin-mailer`, and `webhook-sender`, over `queue`; then the backends that use `store-js` |
   | L4 proof | `cassette`, `doctor`; then `testkit` |

   A rank is no choice. A component that names none of its own layer is at
   rank 0, and any other is one rank above the highest it names there. So
   what is at rank 0 brings nothing of its layer with it, and a rank says
   how long the chain beneath a component is.

   A rank is not counted from an adapter of the layer that a component's
   tests alone run over and its row lists in `tested_over`, as `queue`,
   `sql` and `webhook-sender` run theirs over SQLite: what a test runs a
   component over is no part of the chain it ships.

   Above the five stand Moth's three layers, its core `moth`, its feature
   crates and its hosts: a framework built over the components, which no
   crate of the kit names ([ADR-0012](0012-moth-a-framework-above-the-kit.md)).
   Above Moth, from the bottom up, stand:

   - the `lunarlight` crate, which names none of Moth's crates all the same;
   - the bindings (`bindings/php`, `bindings/bridge`, `bindings/c`,
     `bindings/python`, `bindings/wasm`, `bindings/wit`);
   - the harnesses, the programs that run the components to prove them:
     the fuzz targets and the Rust probes of the TypeScript packages' tests;
   - the tools, programs made of components that a project building on
     Lunarlight runs (`check`).

3. **Two edges that are not downward are allowed, and each is listed,**
   in the order SPEC 2.2 numbers them:
   - Any component names `testkit` and `cassette` as dev-dependencies, and
     the fuzz harness names `testkit` as a dependency of its own. A fake of
     a port is how the crate that declares the port tests itself, a
     recording is how a flow is replayed, and a dev-dependency is not part
     of the crate it tests. `testkit` is never any other kind of
     dependency, and `cassette` as any other kind keeps to its layer.
   - `crypto` names `crypto-rustcrypto`, a rank above it, as a
     dev-dependency, to answer its vectors. The adapter is built on
     `crypto`, and cargo takes that circle from a dev-dependency alone.

   An adapter names the component it adapts, so it stands a rank above it.
   The adapter exists to keep a runtime, or a library that does not build
   everywhere, out of that component. A backend carries out a component's
   port over other ports and reaches neither, and stands a rank above that
   component too.

   No core crate names an adapter or a backend but as a dev-dependency,
   unless its row in the table lists it: whoever calls the core crate
   chooses what carries out its port.

4. **`problem` is always optional, and `testkit` is for tests alone.** A
   dependency on `problem` sits behind a feature that is off by default. A
   dependency on `testkit` is a dev-dependency and nothing else. It is on
   crates.io, so a port written elsewhere runs the suites ours are held to.

5. **No runtime in a core crate.** Every component that is not a runtime
   adapter, the backends among them, builds for `wasm32-unknown-unknown`
   and `wasm32-wasip2`, and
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
   | L0 | `base16ct`, `base64`, `getrandom`, `jiff`, `js-sys`, `serde`, `zeroize` |
   | L1 | `argon2`, `base64`, `blowfish`, `http`, `jiff`, `pbkdf2`, `quick-xml`, `saphyr-parser`, `serde`, `serde_json`, `sha1`, `sha2`, `zeroize` |
   | L2 | `aho-corasick`, `ed25519-compact`, `fixed_decimal`, `hmac`, `icu_calendar`, `icu_datetime`, `icu_decimal`, `icu_list`, `icu_locale_core`, `icu_normalizer`, `jiff`, `markdown`, `oxc_allocator`, `oxc_ast`, `oxc_ast_visit`, `oxc_parser`, `oxc_span`, `oxc_str`, `php-ast`, `php-lexer`, `php-rs-parser`, `proc-macro2`, `regex`, `serde`, `serde_json`, `sha1`, `sha2`, `syn`, `url`, `zeroize` |
   | L3 | `http`, `jiff`, `serde`, `serde_json` |
   | L4 | `aho-corasick`, `jiff`, `serde`, `serde_json` |

   A row may keep a list of its own, which holds its crate whatever its
   role and stands in place of its layer's: every crate of Moth keeps one,
   and so does the adapter `egress-fastly`. A backend keeps to its layer's
   list, as a core crate does. Any other adapter, a binding, a harness and
   the tooling reach outside by their purpose, and are held to no list.

7. **The rules are a test, not a convention.** `lunarlight-arch` reads
   `cargo metadata` and fails on any edge decisions 2 to 6 refuse, and on
   a rank that is not the one a crate's dependencies give it. One table,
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

**Any edge allowed within a layer, each one listed.** A layer would have
no order of its own, and each crate that names one of its layer would be
an exception written beside it. It lost because a list of exceptions
hides an order: `codegen` over `schema` over `json` over `problem` is a
chain, and a list says so nowhere. A rank says it in one number, and the
test computes it.

**No edge within a layer at all.** What two components of a layer share
would always move to a lower layer. It lost because a layer is a kind of
thing and not a height: `schema` is a value as `json` is, and it reads
its documents through `json`. A layer for each step of such a chain would
be a rank by another name, with a name to find for each.

**Adapters in a layer of their own above `egress`.** It lost because
`cassette` and `testkit` are above `egress` and must not be able to ship an
adapter and bring tokio into a test tool. The adapter is part of the `egress`
component, with the runtime split off, so it is placed in its layer, a
rank above it. `testkit` names
the SQLite store as a dev-dependency only, to prove its own SQL suite.

## Consequences

**A project takes one component and gets only what is below it.** `webhook`
is at rank 0 of the engines: it can bring crates of the base and values
layers, and never a redactor or an HTTP client.

**A new crate is placed before it builds.** Adding one means adding a row to
the table, in the same commit.

**Shared code moves down.** When two engines need the same helper, it
goes to a lower layer, or to a component of its own at a lower rank, as
`slack` holds what `gateway` and `chat` both read. An engine that names
another gains a rank, and the diagram shows it.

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
