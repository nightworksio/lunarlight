# Lunarlight — TODO

The one working list. Each work package names the agent that owns it (defined
in `.claude/agents/`), what it reads first, what it must deliver, and when it
counts as done. Read `SPEC.md` and `AGENTS.md` before any package.

Order: **P0 runs first and alone.** After that, packages in the same phase can
run in parallel, each on its own files in the one checkout. Work lands as
signed, atomic commits on `main`, each of which builds, and is checked in
batches before a push. A package's box is ticked once its batch passes.

Where a package's code is lifted from is an internal note, not part of this
repository (AGENTS.md).

---

## P0 — Skeleton (agent: `lunarlight-architect`)

- [x] **P0.1 Workspace.** `Cargo.toml` (resolver 3, edition 2024, MSRV 1.95,
      `publish = false`, all deps in `[workspace.dependencies]` only). `deny.toml`, `clippy.toml`, `rustfmt.toml`,
      `cliff.toml`, `typos.toml`, `lychee.toml`, `rust-toolchain.toml`. A `justfile` with `ci`, `test` (nextest), `wasm`,
      `vectors`, `fuzz`, `coverage`.
- [x] **P0.2 Licence.** Hippocratic 3.0 in `LICENSE.md`. Write `NOTICE.md`
      (source-available, not OSI). Add `SECURITY.md`, `CONTRIBUTING.md`,
      `CODE_OF_CONDUCT.md`.
- [x] **P0.3 Empty component crates** for every crate in SPEC §3, each with
      `#![forbid(unsafe_code)]`, a module doc stating its layer and purpose, and
      no code yet.
- [x] **P0.4 `lunarlight-arch`** tests: (a) layering from `cargo metadata`
      against the table in SPEC §2.2; (b) no core crate depends (transitively, in
      normal deps) on tokio, async-std, async-trait, reqwest or hyper; (c) no
      `#[allow`/`#![allow` in any `src/`; (d) no `unwrap(`/`expect(`/`panic!`/
      `todo!` outside `#[cfg(test)]`; (e) `testkit` is only ever a
      dev-dependency.
- [x] **P0.5 CI** (`.github/workflows/ci.yml`): fmt, clippy, nextest,
      `cargo build --target wasm32-unknown-unknown` and `wasm32-wasip2` for every
      core crate, deny, typos, lychee, arch tests. Pin actions by SHA. CodeQL and
      Scorecard workflows.
- [x] **P0.6 Vectors runner.** `vectors/README.md` defines the vector file
      format (`{ "component", "case", "input", "expect" }`, with `expect` able
      to be an error kind). `just vectors` runs every implementation that
      exists so far and stays green when an implementation doesn't exist yet.
- [x] **P0.7 `.docs/adr/`**: ADR-0001 independence + layering, ADR-0002 async
      model (Send futures, no async-trait, Dyn wrappers), ADR-0003 one answer in
      three languages (vectors), ADR-0004 licence.

Done when `just ci` is green on an empty workspace and the arch tests fail
when you deliberately break each rule (prove it in the PR description).

---

## P1 — Base and values (agent: `lunarlight-extractor`)

Each package: lift from its sources, generalise away the project names,
keep the doc-comment style (every item says *why*), and add tests.

- [x] **P1.1 `secret`.** `Secret<T>`, `SecretText`, `REDACTED`, the `Secrets` port, `EnvSecrets`
      with a caller-named secrets-dir variable, `zeroize`. Test that no `Debug`,
      `Display` or `Serialize` of any type here prints a value.
- [x] **P1.2 `clock` + `rand`.** The ports, and the host's own clock and generator.
- [x] **P1.3 `http`.** The values and the `Http` port, as SPEC §2.2 L1 says, with the
      `DynHttp` wrapper (ADR-0002).
- [x] **P1.4 `problem`.** The `codes!` macro is used by the caller (no built-in codes). RFC 9457
      serialisation. Index generator behind a `index` feature + bin. A
      `problem` feature on `http` for its error conversion. The conversion of
      `secret`'s error lives in `problem` itself: `problem` depends on
      `secret`, so the reverse edge would be a cycle (SPEC 2.1, principle 5).

- [x] **P1.5 `locale`.** Language tags, RFC 4647 matching, fallback chains and
      `Accept-Language`, as SPEC §2.2 L1 says. Vectors.
- [ ] **P1.6 `xml`** (agent: `lunarlight-extractor`). The reader with the bytes
      of every part, the escape helpers and the `problem` conversion, as SPEC
      §2.2 L1 says. Fuzz targets for `parse` and `Reader`. Then `statement`
      reads CAMT through it.
- [ ] **P1.7 `lines`** (agent: `lunarlight-extractor`). One line index for
      every crate that says where a byte is: lines and columns in bytes,
      characters and UTF-16, and the way back, as SPEC §2.2 L0 says. Vectors.
      Then `facts`, `statement`, `markdown` and `doctor` take their lines
      from it.
- [ ] **P1.8 `json`** (agent: `lunarlight-extractor`). JSON read with the
      bytes of every value, and edited by path as byte ranges in the
      file's own style, as SPEC §2.2 L1 says. Vectors, and fuzz targets for
      reading and for each edit.

---

## P2 — Engines (in parallel)

- [x] **P2.1 `redact`** (agent: `lunarlight-extractor`). Deliver key, shape and known-value
      rules, `Stream` with the chunk-boundary hold-back, the report, and a
      **must-not-match corpus** of at least 200 ordinary lines (English + Dutch, bank
      narrative lines, server log lines). Fuzz target.
- [x] **P2.2 `webhook`** (agent: `lunarlight-webhook`). Generic HMAC,
      Standard Webhooks, then the first-wave vendors in SPEC §2.2. Then the second
      wave, each vendor with vectors.
      Write `.docs/webhook-vendors.md`: vendor, scheme, source of the vectors.
      Fuzz target.
- [x] **P2.3 `statement`** (agent: `lunarlight-statement`). CAMT.05x, MT940, CODA,
      PayPal CSV and bank CSV (not PDF). Vectors hold synthetic or fully
      anonymised data only. Self-check,
      ceilings, `detect`. Fuzz each reader.
- [x] **P2.4 `messageformat`** (agent: `lunarlight-extractor`). After `locale`. MF1
      and MF2 through one tree and one validator, plural rules for every
      locale, formatting behind a feature. The MF2 conformance suite passes. The wasm
      size with and without locale data is measured. Fuzz each parser.
- [x] **P2.5 `facts`** (agent: `lunarlight-extractor`). First settle which parser
      reads PHP, and record why. Then the model and the three languages, with
      vectors and a benchmark.
- [ ] **P2.6 `statement`: ABN AMRO and Rabobank** (agent: `lunarlight-statement`).
      How each writes tag 86 of an MT940 file, taken from the bank's own format
      description, with vectors. Waits for those descriptions; the release
      does not wait for it.
- [ ] **P2.7 `markdown`** (agent: `lunarlight-extractor`). CommonMark, GFM
      and MDX read into a tree with byte offsets, as SPEC §2.2 L2 says, never
      stopping the process: each document the parser panics on is refused
      first. Front matter in YAML and TOML read and written back byte for
      byte. Limits, vectors, and a fuzz target over every option.

---

## P3 — Edges and proof (parallel)

- [x] **P3.1 `egress` + `egress-reqwest`** (agent: `lunarlight-extractor`).
      The policy, the outward check with its literal-spelling tests, the pins,
      and the reqwest adapter.
- [x] **P3.2 `egress-fetch` + `egress-spin`** (agent: `lunarlight-extractor`).
      Note the limits honestly: Workers
      fetch cannot pin addresses or certificates, so `outward` there classifies
      the literal host only and the doc says so.
- [x] **P3.3 `testkit`** (agent: `lunarlight-extractor`). Fakes for every
      port so far. The conformance harness comes with P3.6.
- [x] **P3.4 `cassette`** (agent: `lunarlight-extractor`). Format + JSON Schema in
      `schemas/cassette.schema.json`, `Recorder` with the leak gate, `Replay`
      with strict mode, `Ids`.
- [x] **P3.5 `doctor`** (agent: `lunarlight-extractor`). The
      `Check` port and the report. Schema in `schemas/doctor-report.schema.json`, and the three renderers.
- [x] **P3.6 `store`** (agent: `lunarlight-extractor`). The `Kv` and `Sql` ports and
      the migration runner, the conformance harness and both suites in
      `testkit`, and SQLite, Postgres, D1 and Durable Objects.
- [x] **P3.7 `store`: Deno KV and DynamoDB** (agent: `lunarlight-extractor`). Each
      passes `kv_conformance()`.
- [x] **P3.9 `store`: Fastly KV** (agent: `lunarlight-extractor`). In a workspace of
      its own, because Fastly's library brings second versions of crates the rest
      of the graph holds one of. It passes `kv_conformance()`.
- [x] **P3.8 Freeze `cassette` v1.** The owner decides when. Other tools store this
      format, so it is frozen before the first of them does.
- [x] **P3.10 `pace`** (agent: `lunarlight-extractor`). An `Http` that holds
      requests to a token bucket over `Clock` and `Timer`, and refuses them
      past a run's budget, as SPEC §2.2 L3 says.

---

## P4 — Bindings (agent: `lunarlight-bindings`)

- [ ] **P4.1 PHP polyfills** for redact, webhook, statement, cassette, doctor,
      problem, locale, messageformat under `packages/php/`, passing the vectors. The redact package
      ships a Monolog processor.
      The webhook package ships a PSR-15 middleware.
- [ ] **P4.2 `ext-lunarlight`** with ext-php-rs, features per component,
      delegation from the polyfills behind a version check, `// SAFETY:` on every
      unsafe block, PIE metadata. CI builds it on PHP 8.4 and 8.5 (Linux + macOS)
      and runs the vectors through it. Benchmark against the polyfill and put
      the numbers in the README.
- [x] **P4.3 Check the NativePHP constraint.** Find out whether NativePHP
      desktop and mobile can load `ext-lunarlight`. Write the answer and its
      evidence in `.docs/nativephp.md`. If mobile cannot, mobile uses the polyfill only, and that is fine.
- [ ] **P4.4 TS packages + wasm** for webhook, redact, cassette, doctor,
      problem, locale, messageformat under `packages/ts/` and `bindings/wasm`. WebCrypto in the pure-TS
      webhook package. Size budget enforced in CI. A test that runs the packages
      inside `workerd` (Miniflare), because Workers are a target.

---

## P5 — Adoption spikes (agent: `lunarlight-adopter`; draft PRs in the target repositories)

- [ ] **P5.1** to **P5.4**: one component adopted in each of four projects,
      whose existing tests pass unchanged. Which, and what each replaces, is
      in the internal note.

---

## P6 — More languages (agent: per item)

Starts when P4.1, P4.2 and P4.4 are ticked; the release does not wait for it.
The owner's choices for every slice:

- Each new language is a shim over the Rust engine, with no pure twin. Where
  native code cannot load, the same engine runs as a wasm module in a runtime
  written in that language. SPEC 2.3 says so in an "every other language"
  paragraph.
- Every shim sits on the bridge and the C ABI (P6.1, P6.3). JSON and bytes
  cross the boundary; each package builds its own typed values, and a hot
  path is typed only after a measurement asks for it.
- The slices are taken one at a time in the order below.
- A language publishes one native artefact and one package per component at
  the same version; Swift publishes one package. Registries that read built
  files from git (Go, SwiftPM) read them from a mirror repository per
  language, written by the release job.
- The bar is the one Rust, PHP and TS meet: 100% coverage and no surviving
  mutant, with a language's missing tool named in SPEC 4. Every language's
  vectors run in `just ci`; a missing toolchain fails it.
- `unsafe` lives in `bindings/php` and `bindings/c` by name, and in another
  shim only where its tool's generated code is shown to need it, recorded in
  its arch-table row. AGENTS.md rule 5 names them.
- The language slices belong to a new agent, `lunarlight-languages`, defined
  in `agents/` before P6.2; the bridge, the C ABI and WIT belong to
  `lunarlight-bindings`.

Every slice delivers, for the components it names: the shim,
the language's package with the API of the PHP and TS packages, a runner
that reads every file of `vectors/<component>/`, a secrets test that prints
every type holding a credential with every printer the language has, and
the release job for its registry. A language's first slice carries
`redact`, `webhook` (`verify`, `verifyToken`, and `once` through the
question loop), `statement`, `messageformat` and `locale`. `doctor`,
`cassette`, `problem` and `egress`'s address check come in one later slice
that serves every language at once.

- [ ] **P6.1 `bridge`** (agent: `lunarlight-bindings`). `bindings/bridge`,
      `lunarlight-bridge`: the JSON-and-bytes surface lifted out of
      `bindings/wasm`, with `messageformat` and `locale` added, `versions()`,
      the error kinds, and the question loop for ports. A
      `tests/vectors.rs` runs every vector of its engines through the
      surface on the host. `bindings/wasm` keeps only its glue. Size: M.
- [ ] **P6.2 Python** (agent: `lunarlight-languages`). `bindings/python`
      (PyO3, abi3) and `packages/python/<component>`, with a `secret`
      package of the language's own. Wheels for manylinux and musllinux on
      x86_64 and aarch64, macOS arm64 and x86_64, and Windows x64, built by
      maturin and published with PyPI trusted publishing. Size: M.
- [ ] **P6.3 C ABI** (agent: `lunarlight-bindings`). `bindings/c`,
      `lunarlight-c`: handles, owned buffers, error kinds and tasks over the
      bridge, with a committed `lunarlight.h` that CI regenerates and
      compares. Built as a native library and for `wasm32-unknown-unknown`
      with no imports. `// SAFETY:` on every block, and Miri over its tests.
      Size: M.
- [ ] **P6.4 Go** (agent: `lunarlight-languages`). `packages/go/<component>`
      over the core-wasm build run by wazero, so a `CGO_ENABLED=0` build and
      every `GOOS`/`GOARCH` work. Size: M.
- [ ] **P6.5 .NET** (agent: `lunarlight-languages`).
      `packages/dotnet/<component>` over `lunarlight-c`, P/Invoke generated
      by csbindgen, with native libraries for win-x64, win-arm64, linux-x64,
      linux-arm64, linux-musl-x64, osx-arm64 and osx-x64 in one nupkg.
      Size: M.
- [ ] **P6.6 Ruby** (agent: `lunarlight-languages`). `bindings/ruby`
      (magnus, rb-sys) and `packages/ruby/<component>`, with precompiled
      gems for each platform and Ruby minor. Size: M.
- [ ] **P6.7 JVM** (agent: `lunarlight-languages`).
      `packages/jvm/<component>`, for Java 11 and later, Kotlin and Android,
      over the core-wasm build run by Chicory and compiled to JVM bytecode
      when the jar is built. A Panama FFM carrier for Java 22 and later is
      a second box, taken only if a benchmark asks for it. Size: L.
- [ ] **P6.8 Elixir** (agent: `lunarlight-languages`). `bindings/elixir`
      (Rustler) and `packages/elixir/<component>`, with NIFs published with
      rustler_precompiled and `statement` on a dirty CPU scheduler. Size: M.
- [ ] **P6.9 Swift** (agent: `lunarlight-languages`). `lunarlight-c` as an
      XCFramework (iOS, iOS simulator, macOS) and `packages/swift`, published
      through a Package.swift where SwiftPM can read it. Size: M.
- [ ] **P6.10 The proof components through the bridge** (agent:
      `lunarlight-bindings`). `doctor` (report and its renderers), `cassette`
      (reader, replay matching, and the recorder's leak gate, with the host's
      HTTP as a question), `problem`, and `egress`'s address check, in the
      bridge and so in every language at once. Size: M.
- [ ] **P6.11 WIT component** (agent: `lunarlight-bindings`).
      `bindings/wit`: the bridge's surface as a WIT world, built for
      `wasm32-wasip2`, with its vectors run under wasmtime, for Spin and
      wasmCloud applications in any language. Size: M.

Not now, each with what would change that:

- **napi-rs for Node.** The TS packages already run the wasm build in Node.
  It is worth doing only if a benchmark of `redact` on a Node server shows
  the module is the bottleneck. Then it is a `useNative()` beside `useWasm()`.
- **Dart/Flutter.** Size L, low demand, and pub.dev scores a licence that is
  not OSI-approved lower. Worth doing when an application asks.
- **UniFFI as the shared layer.** Its licence (MPL-2.0) is one `deny.toml`
  refuses, its async foreign traits need `async-trait`, and the records it
  generates print their fields.

---

## P7 — More components (agent: per item)

- [ ] **P7.1 `signature`: the older schemes.** (agent: `lunarlight-extractor`,
      M) The Cavage draft as a module of its own (its `Signature` header read
      within bounds; the signing string from `(request-target)`, `(created)`,
      `(expires)` and the named headers; the legacy `Digest` header; the
      `Date` or `created` window with a caller's skew; `hs2019` leaving the
      algorithm to the key), and Data Integrity `eddsa-jcs-2022` proofs over
      json's canonical form, held by the W3C vectors. Sign-and-verify vectors
      with JWK keys, and a fuzz target for the `Signature-Input` reader.
- [ ] **P7.2 `markdown`: vectors and fuzz targets for `chat` and `html`.**
      (agent: `lunarlight-extractor`, M) Case kinds for a profile and its
      Markdown, for chunks and for `html`'s three forms; fuzz targets
      `markdown_chat`, `markdown_chunk` and `markdown_html`.
- [ ] **P7.3 Typed records and a seal over the store.** (agent:
      `lunarlight-extractor`, M) Compare-and-set records with a type of their
      own over `Kv`, and values sealed through `lunarlight-crypto`'s `Sealer`
      in its one sealed form.
- [ ] **P7.4 `store-spin`.** (agent: `lunarlight-extractor`, M) A `Kv`
      adapter over Spin's key-value store, run under wasmtime in CI.
- [ ] **P7.5 `yaml`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, L) A bounded YAML reader at L1, with vectors, and
      PHP and TS twins that hand off to Rust where it loads.
- [ ] **P7.6 arch: what each layer may use from outside.** (agent:
      `lunarlight-architect`, M) A per-layer allow-list of outside crates and
      a list of the runtime crates no core crate may reach, checked over every
      workspace (Q1.1).

---

## Q — Quality and architecture (agent: per item)

What a review of the committed code asks to change, from the architecture
down to names. Each item gives where (`path:line`), what is wrong and why it
matters, the change, the agent that owns it and a size (S, M or L). An item
marked **(owner)** changes a public API or waits on the owner's choice. Each
group is in order of impact.

### Q0 What the owner chose

Every **(owner)** item below is decided; take it as written here.

- **Q1.3:** a component-by-binding table in SPEC 2.3, and `locale` in the
  wasm module with its data as a separate entry and a size budget;
  `messageformat` follows.
- **Q1.4:** TS `statement` gets pure TS readers as its fallback, held by the
  vectors like every other twin.
- **Q1.5:** the JS glue moves out of `lunarlight-store` into a new L3 crate,
  `lunarlight-store-js`.
- **Q1.6:** `testkit::vectors` reads `vectors/<component>/` at test time, and
  the build scripts and `include_dir` go.
- **Q2.1:** one naming rule (`<Port>Error` for ports, `Error` + `Kind` for
  readers, `kind() -> &'static str`, every public error enum
  `#[non_exhaustive]`), checked by an arch rule.
- **Q2.2:** `Limits` wherever a caller sets them, `MOST_<WHAT>` for fixed
  ones, and a cassette reader whose limits a caller sets.
- **Q2.3:** one withheld-text type from `secret::withheld` in every error that
  quotes another system, `egress`'s `Unresolved` included.
- **Q2.4:** the PHP and TS withholder lives in the `secret` packages, and
  `problem` re-exports it.
- **Q2.5 and Q4.1:** PHP and TS webhook `Key` take the `secret` packages'
  `Secret`, with a test on every printer. It lands first, as soon as the
  webhook packages are free.
- **Q2.6:** one position shape: `facts::Location` becomes a byte range plus
  `lines::Position`, and `doctor::Location` converts from it.
- **Q3.1:** a new L0 crate, `lunarlight-port`, with `Boxed` and a `port!`
  macro; until it lands, `doctor` and `webhook` re-export
  `lunarlight_secret::Boxed`.
- **Q3.2:** one internal package per language for the byte and text helpers,
  and a PCRE failure throws instead of reading as an empty string.
- **Q4.7:** `clippy::arithmetic_side_effects` is denied in every core crate,
  and arch checks the lint per row.
- **Q5.4:** PHP cassette replay gets PSR-18 and Symfony HttpClient adapters,
  as Composer suggestions, held by the same vectors.
- **Q5.5:** an unbalanced statement is a value in every language, as Rust's
  `check()` returns it; the PHP binding changes.
- **Q6.1:** every branch of the binding glue moves into tested Rust; the glue
  files are excluded from coverage and mutants by name, with the reason and a
  line cap per file.
- **Q9.5:** AGENTS.md, TODO.md and `cliff.toml` describe how work lands:
  signed commits on main, checked in batches before a push.

### Q1 Architecture

- [ ] **Q1.1 The architecture rules stop at the root workspace.**
      (agent: `lunarlight-architect`, M) `Cargo.toml:5`,
      `crates/lunarlight-arch/src/workspace.rs:115`,
      `standalone/lunarlight-store-fastly-kv/Cargo.toml`,
      `packages/ts/problem/test/rust/probe/Cargo.toml`. `Workspace::read`
      reads one `cargo metadata`, so the Fastly KV adapter, the fuzz
      targets and the probe crate are under none of the five rules: no
      layer check, no source scan for `#[allow]`, `unwrap` or a leaking
      derive, no lint inheritance check. `bindings/php` is about to become a
      workspace of its own too, and it is the one crate whose `unsafe`
      blocks the scan holds to `// SAFETY:`. Change: the rules read every
      Cargo workspace under the root (a list in the table, so a new one
      cannot be missed), with rows for their crates; the fuzz workspace
      takes the source rules but not the ban on panics.
- [ ] **Q1.2 No crate is built alone, so "take what you need" is not
      proven.** (agent: `lunarlight-architect`, M)
      `.github/scripts/wasm.sh:20`, `justfile:33`, `justfile:42`. Every build
      unifies features across the workspace: wasm.sh builds all core crates
      in one `cargo build`, and clippy and the suite run `--workspace`. A crate
      that compiles only because a sibling turned on a feature of a shared
      dependency (`jiff/serde`, `serde/derive`, `serde/std`) passes every gate
      and fails for a user who takes it alone. Change: `cargo hack check --each-feature
      --no-dev-deps` per crate on the host, and per core crate on both wasm32
      targets, in CI (nightly if it is slow) and in a `just` recipe.
- [ ] **Q1.3 SPEC does not say which components each binding carries.**
      **(owner)** (agent: `lunarlight-bindings`, M) `SPEC.md:39`,
      `SPEC.md:616`, `bindings/wasm/Cargo.toml:18`,
      `bindings/php/Cargo.toml:25`. SPEC 1.1 points at 2.3 for the list,
      and 2.3 names the extension's five features but not the module's. The
      extension carries `locale` and `messageformat`; the module does not, so
      the TS `locale` package never reaches Rust, against the rule that Rust
      is the engine wherever a binding can load it. Question: add `locale`
      (and `messageformat` once its TS package exists) to the module with a
      size budget each, or write in SPEC 2.3 that they stay pure TS because
      of size? Recommended: a table in SPEC 2.3 (component × extension ×
      module × why), and a `locale` feature in the module with its data in a
      separate entry, as the likely-subtags size note already suggests.
- [ ] **Q1.4 The TS `statement` package has no fallback.** **(owner)**
      (agent: `lunarlight-bindings`, S)
      `packages/ts/statement/src/read.ts:84`, `SPEC.md:621`. SPEC 2.3 says
      every TS package runs its own code when it is not handed the module;
      this one throws. Question: port the readers to TS, or name the
      module-only packages in SPEC 2.3 as an exception with its reason (a
      bank file is read on a server or in a Worker that can afford the
      module)? Recommended: the exception, written in SPEC 2.3 and in the
      package's README, with a test that the error names `useWasm`.
- [ ] **Q1.5 `lunarlight-store` exports its adapters' JavaScript glue.**
      **(owner)** (agent: `lunarlight-extractor`, M)
      `crates/lunarlight-store/src/lib.rs:39`, `crates/lunarlight-store/src/js.rs:1`.
      `pub mod js` (statement splitting, value conversion, error wording for
      SQLite behind a JS binding) is public API of the port crate, behind
      its `js` feature, though only `store-d1`, `store-durable-object` and
      `store-deno-kv` use it. Every change to that glue is then a change to
      the port's API. Change: a crate `lunarlight-store-js` in L3, placed in
      the table as an adapter of `store`, which the three adapters depend
      on; `store` keeps the ports and the migration runner only.
- [ ] **Q1.6 The vectors reach each runner through a build script that
      ships with the library.** **(owner)** (agent: `lunarlight-architect`, M)
      `crates/lunarlight-lines/build.rs:9` and the ten others beside each
      `tests/vectors.rs`, `crates/lunarlight-arch/src/runners.rs:51`. Eleven
      identical `build.rs` exist only so that `include_dir!` sees a vector
      added after the last build. A build script is part of the published
      crate, so every user compiles and runs one that does nothing for them,
      and `include_dir!` points outside the package. Question: keep it, or
      have `lunarlight_testkit::vectors` read the directory when the test
      runs (testkit already lifts `std::fs::read_dir`) and drop the build
      scripts and `include_dir`? Recommended: read at run time; the runner
      rule of `lunarlight-arch` then checks for the testkit call instead.
- [ ] **Q1.7 SPEC 2.1 principle 5 is held by nothing, and has gaps.**
      (agent: `lunarlight-extractor` for the impls, `lunarlight-architect`
      for the rule, M) No `Explain` for `RandomError`
      (`crates/lunarlight-rand/src/random.rs:90`), `lines::Error`
      (`crates/lunarlight-lines/src/error.rs:11`), `RuleError`
      (`crates/lunarlight-redact/src/error.rs:11`), `facts::Error`
      (`crates/lunarlight-facts/src/facts.rs:369`), `ReadError` and scrub's
      `Refused` (`crates/lunarlight-cassette/src/read.rs:20`,
      `crates/lunarlight-cassette/src/scrub.rs:74`), `ChallengeError` and
      `LinkError` (`crates/lunarlight-http/src/challenge.rs:131`,
      `crates/lunarlight-http/src/link.rs:127`), `SeenError`
      (`crates/lunarlight-webhook/src/seen.rs:16`), `Unresolved`, `NotAHost`
      and `NotAnOrigin` (`crates/lunarlight-egress/src/resolver.rs:30`,
      `hosts.rs:109`, `origins.rs:133`). `redact`, `facts` and `cassette`
      have no `problem` feature at all, and `lunarlight-problem` converts
      `SecretError` but not the other L0 errors. A caller that maps every
      error to a `Problem` meets these as holes. Change: the missing impls
      (the L0 ones in `lunarlight-problem`), and an arch rule: a core crate
      with a public error type has a feature named `problem` that turns on
      only the optional `lunarlight-problem` dependency, and each public
      error type implements `Explain` under it.

### Q2 API and cross-crate consistency

- [ ] **Q2.1 Error types are named and shaped five ways.** **(owner)**
      (agent: `lunarlight-extractor`, L) `FooError` (`HttpError`,
      `SecretError`, `TagError`, `StoreError`, `RuleError`, `RandomError`),
      `Error` with `Kind` (`json`, `xml`, `markdown`), `Error` as an enum
      (`statement`, `lines`), `MessageError` with `ErrorKind`
      (`crates/lunarlight-messageformat/src/error.rs:9`), and `ReadError`
      (`cassette`). `kind()` answers a `&'static str` in most
      (`crates/lunarlight-webhook/src/refused.rs:74`) and an enum in three
      (`crates/lunarlight-json/src/error.rs:131`,
      `crates/lunarlight-xml/src/error.rs:118`,
      `crates/lunarlight-markdown/src/error.rs:124`); `lines` and `facts`
      have none, though vectors match on kinds. `#[non_exhaustive]` is on
      `lines::Error`, `statement::Error` and `RandomError` and on no other
      public error enum, so adding a kind after 0.1 breaks some crates'
      users and not others'. Question: which convention? Recommended:
      `<Port>Error` for the errors of ports, which travel across crates;
      `Error` with a `Kind` for readers; every error with `kind() ->
      &'static str` in the vectors' `snake_case`; every public error enum
      `#[non_exhaustive]`; an arch rule for the last two.
- [ ] **Q2.2 Limits have six vocabularies.** **(owner)**
      (agent: `lunarlight-extractor`, M) `Ceilings`
      (`crates/lunarlight-statement/src/ceiling.rs:18`), `Limits<BYTES, DEPTH>`
      (`lunarlight-lines`), constants `LONGEST`
      (`crates/lunarlight-cassette/src/lib.rs:86`,
      `crates/lunarlight-locale/src/tag.rs:46`,
      `crates/lunarlight-messageformat/src/tree.rs:45`), `DEEPEST`
      (`crates/lunarlight-facts/src/lib.rs:74`,
      `crates/lunarlight-messageformat/src/tree.rs:48`), `MOST`
      (`crates/lunarlight-http/src/request.rs:59`,
      `crates/lunarlight-locale/src/accept.rs:27`,
      `crates/lunarlight-messageformat/src/format.rs:38`) and `MOST_BYTES`
      (`crates/lunarlight-http/src/challenge.rs:13`,
      `crates/lunarlight-http/src/link.rs:11`). A cassette's 16 MiB cannot be
      changed by its caller, while a JSON document's can. A user learns each
      crate's word anew. Change: one vocabulary, `Limits` where a caller may
      set them and `MOST_<WHAT>` constants for fixed ones, with a cassette
      reader that takes `Limits` like the other readers.
- [ ] **Q2.3 Errors that quote another system each withhold its words on
      their own, and one does not.** **(owner)** (agent:
      `lunarlight-extractor`, S) `crates/lunarlight-egress/src/resolver.rs:30`
      (`Unresolved(pub String)`), `crates/lunarlight-webhook/src/seen.rs:16`,
      `crates/lunarlight-store/src/error.rs:43`,
      `crates/lunarlight-http/src/error.rs:59`. A resolver's message can quote
      a DNS-over-HTTPS address with its token, and `Unresolved` keeps it as
      it was, in a public field anyone can fill. Change: one type in
      `lunarlight_secret::withheld` for "another system's words, withheld"
      (a `Quoted` with `new` and `Display`), held by all four.
- [ ] **Q2.4 PHP and TS keep the withholder in `problem`; Rust keeps it in
      `secret`.** **(owner)** (agent: `lunarlight-bindings`, M)
      `crates/lunarlight-secret/src/withheld.rs:1`,
      `packages/php/problem/src/Withholder.php`,
      `packages/ts/problem/src/withheld.ts`. The packages mirror the crates
      everywhere else; a PHP user who needs only the withholder installs
      `problem` for it, and its parity test lives in a package whose crate
      does not hold the code. Change: the withholder in the `secret`
      packages, re-exported by `problem` as the crate does.
- [ ] **Q2.5 A webhook key is a `Secret` in Rust and a string in PHP and
      TS.** **(owner)** (agent: `lunarlight-webhook`, S)
      `crates/lunarlight-webhook/src/key.rs:12`,
      `packages/php/webhook/src/Key.php:18`,
      `packages/ts/webhook/src/delivery.ts:11`. PHP wraps the string in
      `SensitiveParameterValue`; TS keeps it plain (see Q4.1). The `secret`
      packages exist to carry exactly this. Change: `Key` takes the
      package's `Secret` in PHP and TS, as `Key::new` takes `Secret<String>`.
- [ ] **Q2.6 Positions have four shapes.** **(owner)** (agent:
      `lunarlight-extractor`, S) `crates/lunarlight-facts/src/location.rs:15`
      (`start`, `end`, `line`, `column` in characters),
      `crates/lunarlight-lines/src/position.rs:12`,
      `crates/lunarlight-lines/src/place.rs:15`,
      `crates/lunarlight-doctor/src/location.rs:44`. A tool that turns a fact
      into a doctor finding converts by hand, and the column unit is fixed
      in `facts`. Change: `facts::Location` holds a byte range and a
      `lines::Position`, and `doctor::Location` gains `From<(file,
      Position)>`.

### Q3 Duplication

- [ ] **Q3.1 Every port repeats its plumbing.** **(owner)** (agent:
      `lunarlight-architect`, M) `type Boxed` is defined four times
      (`crates/lunarlight-clock/src/timer.rs:35`,
      `crates/lunarlight-doctor/src/check.rs:50`,
      `crates/lunarlight-secret/src/port.rs:24`,
      `crates/lunarlight-webhook/src/seen.rs:55`), though `doctor` and
      `webhook` already depend on `secret`, whose `Boxed` `http` and `store`
      re-export. The `&`, `Box` and `Arc` forwards are written by hand in
      eight ports (`Clock`, `Timer`, `Check`, `Resolver`, `Http`, `Random`,
      `Secrets`, `Seen`), and the `Dyn…` twin with its two `dyn` impls in
      six of them, while `store` writes both by a macro
      (`crates/lunarlight-store/src/kv.rs:201`,
      `crates/lunarlight-store/src/sql.rs:241`). Change at once: `doctor` and
      `webhook` re-export `lunarlight_secret::Boxed`. Question: a new L0
      crate `lunarlight-port` with `Boxed` and one `port!` macro that
      writes the twin and the forwards, or keep them by hand? Recommended:
      the crate; ADR-0002 then names it.
- [ ] **Q3.2 PHP and TS packages each carry their own byte and text
      helpers.** **(owner)** (agent: `lunarlight-bindings`, M) Rust's lossy
      UTF-8 reading is copied three times
      (`packages/php/cassette/src/Internal/Text.php:28`,
      `packages/php/doctor/src/Internal/Utf8.php:24`,
      `packages/php/problem/src/Internal/Text.php:20`), and the doctor's copy
      lacks the possessive `++` the others have; each casts
      `(string) preg_replace(...)`, so a PCRE failure on a long text gives
      an empty string instead of an error. Form decoding is in
      `packages/php/cassette/src/Internal/Bytes.php:33` and
      `packages/php/webhook/src/Internal/Form.php:33`. In TS, `utf8` is in
      `packages/ts/cassette/src/bytes.ts:8`, `packages/ts/redact/src/bytes.ts:11`
      and `packages/ts/webhook/src/bytes.ts:8`, `joined` in
      `packages/ts/redact/src/bytes.ts:51` and
      `packages/ts/webhook/src/bytes.ts:108`, base64 in
      `packages/ts/cassette/src/bytes.ts:37` and
      `packages/ts/webhook/src/bytes.ts:86`. Question: an internal package per
      language (`nightworksio/lunarlight-bytes`,
      `@nightworksio/lunarlight-bytes`), or these helpers in the `secret`
      packages, which most of them already require? Recommended: an internal
      package, marked as such, so `secret` stays about secrets; the PCRE
      failure becomes an exception in the one copy.
- [ ] **Q3.3 The PHP glue converts a JSON value to PHP twice.** (agent:
      `lunarlight-bindings`, S) `bindings/php/src/json.rs:14`,
      `bindings/php/src/redact/value.rs:195`. `php_of` repeats the scalar
      arms of `json::php`, number rule included. Change: `php_of` calls
      `json::php` for scalars.
- [ ] **Q3.4 `redact` has two `is_space`, and three crates split lines
      their own way.** (agent: `lunarlight-extractor`, S)
      `crates/lunarlight-redact/src/block.rs:250`,
      `crates/lunarlight-redact/src/fields.rs:463` (the same function);
      `crates/lunarlight-redact/src/rules.rs:38`,
      `crates/lunarlight-doctor/src/shown.rs:143`,
      `crates/lunarlight-testkit/src/mutate.rs:426` beside
      `lunarlight_lines::split`. Change: one `is_space` in `redact`'s
      `scan.rs`; each line splitter either calls `lunarlight_lines::split`
      with its `Ends`, or says in its doc comment why its rule differs.
- [ ] **Q3.5 The PHP and TS polyfills each hand-write the version the
      engine must have.** (agent: `lunarlight-architect`, S)
      `packages/php/redact/src/Internal/Extension.php:19` and the same line
      in `locale` and `webhook`, `packages/ts/redact/src/wasm.ts:13`,
      `packages/ts/webhook/src/wasm.ts:15`,
      `packages/ts/statement/src/read.ts:10`. The engines answer
      `CARGO_PKG_VERSION` (`bindings/php/src/version.rs:28`), so the first
      release that forgets one of six literals turns its hand-off off without
      a failing test. Change: one test (in `lunarlight-arch`, which reads the
      root manifest) that every such constant, `package.json` and
      `composer.json` version equals `workspace.package.version`.

### Q4 The five rules

- [ ] **Q4.1 The TS webhook package prints its signing keys.** **(owner)**
      (agent: `lunarlight-webhook`, M)
      `packages/ts/webhook/src/delivery.ts:11`,
      `packages/ts/webhook/src/delivery.ts:36`. `Key` is a plain interface
      with `secret: string`, and `Delivery` holds the keys, so
      `console.log(delivery)`, a thrown error that carries it, or
      `JSON.stringify` writes every key in full. That breaks rule 3, which
      the Rust `Key` keeps with `Secret<String>` and PHP with
      `SensitiveParameterValue`. Change: `Key.secret` is the `Secret` of
      `@nightworksio/lunarlight-secret` (see Q2.5), with a test that
      `inspect`, `String` and `JSON.stringify` of a `Delivery` show no key.
- [ ] **Q4.2 Rule 3 has a net in Rust and none in PHP or TS.** (agent:
      `lunarlight-architect`, M) `crates/lunarlight-arch/src/source.rs:77`
      holds Rust; each PHP and TS leak on record (doctor's `Secret`, the
      cassette's exchanges, Q4.1) was found by reading. Change: a test
      in `packages/php/tools` and one in `packages/ts/tools` that reads every
      class, interface and type under `src/`, takes the arch rule's word
      list from one shared file, and fails on a property named like a
      credential whose type is not the package's `Secret` or `SecretText`;
      and a test that each class holding one defines `__debugInfo` and
      refuses `__serialize` (PHP), or `toJSON` and the inspector symbol (TS).
- [ ] **Q4.3 The PHP glue claims `Sync` for a store that holds a
      `RefCell`.** (agent: `lunarlight-bindings`, S)
      `bindings/php/src/webhook/verified.rs:106`. The `// SAFETY:` line
      argues that PHP calls on one thread, which holds for each request but
      is not checked: a ZTS build, or a later change that keeps the store
      past `once`, makes it a data race with no failing test. Change: hold
      the store in `send_wrapper::SendWrapper` (already a workspace
      dependency), which fails loudly on another thread, and drop the
      `unsafe impl`.
- [ ] **Q4.4 The PHP binding copies the workspace's lints by hand.**
      (agent: `lunarlight-architect`, S) `bindings/php/Cargo.toml:58`,
      `Cargo.toml` `[workspace.lints]`. A lint added to the workspace is
      missed there, and nothing fails. Change: an arch rule that a crate
      allowed `unsafe` declares every workspace lint at the same level or
      stricter, `unsafe_code` aside.
- [ ] **Q4.5 A crate with a `clippy.toml` of its own is not held to the
      workspace's settings.** (agent: `lunarlight-architect`, S)
      `crates/lunarlight-arch/src/manifests.rs:266`,
      `crates/lunarlight-arch/clippy.toml:9`. `drift` runs for `Bans::Lifts`
      only, so the ten adapters, the tooling and the Fastly KV workspace may
      drop `allow-unwrap-in-tests` or `doc-valid-idents`; their
      `doc-valid-idents` already lacks `MathML`. Change: run the settings
      half of `drift` for `Bans::Own` too.
- [ ] **Q4.6 The runtimes a core crate may not reach are five.** (agent:
      `lunarlight-architect`, S) `crates/lunarlight-arch/src/table.rs:188`.
      `smol`, `async-executor`, `async-io`, `async-global-executor`,
      `futures-executor` (its `block_on`), `mio`, `actix-rt` and `glommio`
      each bring a runtime or block a thread and pass the rule. Change: list
      them, each with what it is.
- [ ] **Q4.7 Integer overflow is the panic path no rule covers.**
      **(owner)** (agent: `lunarlight-architect`, M) `Cargo.toml`
      `[workspace.lints.clippy]`. `+`, `*` and `-` on lengths and counts
      panic in a debug build and wrap in a release one, in readers of
      untrusted text; the fuzz targets catch it only where they reach.
      Question: deny `clippy::arithmetic_side_effects` in the readers
      (`json`, `xml`, `markdown`, `statement`, `messageformat`, `locale`,
      `http`, `cassette`, `lines`), or in every core crate, or rely on fuzzing
      with debug assertions? Recommended: the readers, through a lint table
      the arch rule checks per row.
- [ ] **Q4.8 PHP mutation suppressions carry no reason.** (agent:
      `lunarlight-bindings`, S) `packages/php/redact/src/Internal/KeyLines.php:113`,
      `:127`, `:134`, `:135`, `packages/php/redact/src/Internal/Rules.php:90`,
      `:239`, `:293`, `:552`, `:559`, `:569`, `packages/php/redact/src/Keys.php:147`,
      `packages/php/redact/src/Shape.php:170`,
      `packages/php/redact/src/Stream.php:159`, `:160`,
      `packages/php/redact/src/Internal/Pattern.php:69`. Rust writes each
      skip with its reason in `.cargo/mutants.toml`, and the TS `Stryker
      disable` lines each say why; these sixteen say nothing, so a reader
      cannot tell an equivalent mutant from a missing test. Change: a reason
      on each, or a test instead, and a test in `packages/php/tools` that
      refuses a bare `@infection-ignore-all` and a TS one for a `Stryker
      disable` without a colon.
- [ ] **Q4.9 The webhook `Jwks` prints every key it holds.** (agent:
      `lunarlight-webhook`, S) `crates/lunarlight-webhook/src/openid.rs:70`.
      Its derived `Debug` writes the whole JSON, so a key set that holds a
      private key by mistake (a JWK with `d`) is printed with it. Change: a
      `Debug` that lists the key ids, and a test with a `d` member.

### Q5 Cross-language parity

- [ ] **Q5.1 A redacted value has three depths.** (agent:
      `lunarlight-extractor` and `lunarlight-bindings`, M)
      `crates/lunarlight-redact/src/redactor.rs:150` (no bound, recursive),
      `packages/php/redact/src/Redactor.php:41` (256),
      `packages/ts/redact/src/json.ts:4` (a thousand),
      `bindings/wasm/src/redact.rs:165` (1 024). A value 300 deep gets three
      answers, and no vector holds one. The Rust walk calls itself per
      level, so a value built in code, or read with `unbounded_depth` as
      the module does, can end the process on the stack, which a wasm host
      cannot catch. Change: one bound for all three, a loop with an
      explicit stack in Rust, and vectors at the bound and one past it.
- [ ] **Q5.2 `secret` and `problem` have three implementations and no
      vectors.** (agent: `lunarlight-bindings`, M)
      `packages/ts/problem/test/rust/expected.json`,
      `packages/ts/problem/test/rust/probe/Cargo.toml`,
      `packages/php/problem/tests/RustAnswersTest.php:24`. The withholder is
      held to Rust by digests of the probe's answers to inputs that PHP
      scrapes out of a Rust test file's string literals, and a PHP test
      reads a file of the TS package. The marker spelling,
      `problem+json`, the index format and the `retry` and `file`
      sentences are held by no vector. Change: `vectors/secret/` and
      `vectors/problem/` with whole answers, a Rust runner in each crate,
      and the PHP and TS runners; the probe crate and the digest file go.
- [ ] **Q5.3 PHP and TS tests read constants out of Rust source text.**
      (agent: `lunarlight-architect`, M)
      `packages/php/tools/src/RustConstants.php:14`,
      `packages/php/redact/tests/RustSourceTest.php:86`,
      `packages/php/cassette/tests/RustSourceTest.php:25`,
      `packages/php/problem/tests/RustSourceTest.php:22`,
      `packages/php/secret/tests/RustSourceTest.php`,
      `packages/ts/redact/test/rust.ts`. Word lists, limits and patterns are
      parsed out of `.rs` files with a regular expression, so the Rust
      source's layout is an interface of the PHP and TS suites, and a
      constant built by a `const fn` or a macro cannot be read. Change: the
      shared tables in `vectors/<component>/tables.json`, which a Rust test
      writes and fails on when it is stale, and which every runner reads.
- [ ] **Q5.4 SPEC promises PHP cassette replay for Guzzle and Symfony
      HttpClient, and there is none.** **(owner)** (agent:
      `lunarlight-bindings`, M) `SPEC.md:603`, `packages/php/cassette/src`.
      The package has its own `Http`, `Sent` and `Received` and no adapter to
      either client. Question: add PSR-18 and Symfony `HttpClientInterface`
      adapters as optional parts (suggested, not required), or reword SPEC?
      Recommended: PSR-18 (which Guzzle implements) and Symfony, each in its
      own namespace with its dependency under `suggest`.
- [ ] **Q5.5 A statement that does not add up is an exception in PHP and
      a value in TS.** **(owner)** (agent: `lunarlight-statement`, S)
      `bindings/php/src/statement.rs:173`,
      `bindings/wasm/src/statement.rs:103`. The two bindings of one engine
      give its callers different shapes, and the PHP polyfill to come must
      pick one. Question: which? Recommended: a value in both, as Rust's
      `check()` returns one, with the unbalanced kind in the vectors.

### Q6 Tests

- [ ] **Q6.1 The glue is outside the coverage floor and the mutants.**
      **(owner)** (agent: `lunarlight-architect`, M)
      `bindings/php/Cargo.toml:18`, `.cargo/mutants.toml` (`exclude_globs`),
      `.github/scripts/coverage.sh:22`. The PHP extension has no Rust test
      target, so llvm-cov sees none of its lines and cargo-mutants has no
      test to kill a mutant with; `bindings/wasm/src/js.rs` is compiled for
      wasm32 only and excluded from the mutants. Both are tested from PHP or
      JavaScript, but nothing measures how much. Question: measure them
      from their hosts (an instrumented build loaded by PHPUnit and by
      Node, merged into the report), or move every branch out of the glue
      into tested Rust and exclude the glue by name with its reason?
      Recommended: the second, with a line cap per glue file.
- [ ] **Q6.2 Assertions that would pass for the wrong error.** (agent:
      `lunarlight-extractor`, S) `crates/lunarlight-markdown/src/guard/tests.rs:51`,
      `crates/lunarlight-json/src/parse/tests.rs:152`,
      `crates/lunarlight-problem/src/index/tests.rs:88`, `:89`,
      `crates/lunarlight-cassette/src/scrub/tests.rs:77`, `:81`,
      `crates/lunarlight-doctor/tests/vectors.rs:397`, `:399`. Each checks
      `is_err()`, so a mutant that refuses for another reason (a depth
      limit hit as a syntax error) survives. Change: assert the kind, and
      the place where the error has one.
- [ ] **Q6.3 P2.4 is ticked without its fuzz targets, and three readers
      have none.** (agent: `lunarlight-extractor`, S) `TODO.md` P2.4,
      `fuzz/Cargo.toml`. There is no target for the MF1 and MF2 parsers, nor
      for `locale`'s `Tag::parse`, `Accept-Language` and ranges, nor for
      `http`'s `Challenge` reader, all of which read text a stranger wrote.
      Change: `messageformat_parse` (both syntaxes, then validate and
      format), `locale_read` and `http_challenge`, with dictionaries.
- [ ] **Q6.4 The `facts` benchmark holds nothing.** (agent:
      `lunarlight-architect`, S)
      `crates/lunarlight-facts/benches/full_pass.rs:25`, `SPEC.md:440`.
      SPEC says a benchmark holds a full pass to seconds; no job or recipe
      runs it, and it reads PHP and Blade only. Change: a nightly job and a
      `just bench` that run it and fail over `MOST`, with TypeScript and
      Rust sources in the mix.

### Q7 Performance and safety

- [ ] **Q7.1 The glue turns failures into defaults.** (agent:
      `lunarlight-bindings`, S) `bindings/php/src/statement.rs:157`, `:163`,
      `:175`, `bindings/wasm/src/failure.rs:64`,
      `bindings/php/src/redact/redactor.rs:121`,
      `bindings/php/src/webhook/time.rs:34`, `:39`. A statement that cannot
      be written becomes `null` or `""`, a negative `longest_line` becomes 0
      (hold nothing), and an unreadable date becomes 1970. Each hides a bug
      as an answer. Change: an exception (PHP) or a failure (wasm) for each,
      and a test that a negative line length is refused as the polyfill
      refuses it.
- [ ] **Q7.2 `useWasm` can be undone by an earlier call, and never says
      why it refused.** (agent: `lunarlight-bindings`, S)
      `packages/ts/redact/src/wasm.ts:53`, `packages/ts/webhook/src/wasm.ts:52`,
      `packages/ts/statement/src/read.ts:66`. It clears the module, then
      awaits: the call whose promise settles last wins, not the last call,
      and meanwhile redactors are made with the TS engine. A refused module
      (another version, not started) gives `false` and nothing more, which
      makes a version slip silent in production. Change: a call counter so
      only the latest call sets the module, and a reason the caller can read
      (`useWasm` answers `{ used, why }` or a `whyNot()`), in one copy that
      the three packages share.

### Q8 Dependencies

- [ ] **Q8.1 Three lockfiles are watched by no one.** (agent:
      `lunarlight-architect`, S) `.github/dependabot.yml:8`. Dependabot reads
      the root `Cargo.lock`, `packages/ts` and `.github/workerd`, but not
      `packages/php/tools/composer.lock`, `fuzz/Cargo.lock` or
      `standalone/lunarlight-store-fastly-kv/Cargo.lock`, and no job runs
      `composer audit` as `ts-audit` runs `pnpm audit`. Change: the three
      ecosystems in dependabot with the same cooldown, and a `php-audit` job.
- [ ] **Q8.2 The registry and CLDR data have no freshness check.** (agent:
      `lunarlight-architect`, S) `crates/lunarlight-locale/data/regenerate.py`,
      `crates/lunarlight-messageformat/data/regenerate.py`,
      `.github/workflows/pins.yml`. The weekly check names newer tool pins
      but not a newer IANA registry or CLDR release, so tags go stale
      unseen. Change: pins.py reads the registry's date and CLDR's version
      from the data files' first lines and names a newer one.

### Q9 Docs and style

- [ ] **Q9.1 ADR-0003 does not record that Rust is the engine.** (agent:
      `lunarlight-architect`, S)
      `.docs/adr/0003-one-answer-in-three-languages.md:53`, `:79`. It decides
      on shared vectors and pure twins, but not that the extension or the
      module answers wherever it loads and that a test proves the hand-off;
      its last consequence says `just vectors` runs nothing until P4, which
      is not so. Change: the decision and its proof in ADR-0003, edited in
      place, and the stale consequence removed.
- [ ] **Q9.2 Decisions that have no ADR.** (agent: `lunarlight-architect`,
      M) `.docs/adr/README.md:22`. Cargo workspaces of their own (`fuzz/`,
      `standalone/`, `bindings/php`), components that are Rust only (`xml`,
      `json`, `lines`, `facts`, `markdown`) and what gives one twins, a
      reader's error as a kind and a `Place`, the frozen cassette format,
      and the generic table of `lunarlight-arch`. Change: one ADR each,
      numbered on.
- [ ] **Q9.3 The README describes another set of twins.** (agent:
      `lunarlight-architect`, S) `README.md:15`, `README.md:19`. It says
      `messageformat` is also in PHP and TS, which it is not, and leaves out
      `locale`, `cassette`, `doctor`, `problem` and `secret`, which are; it
      calls each package pure, where SPEC 1.1 makes Rust the engine. Change:
      the README states the binding table of Q1.3 and the hand-off.
- [ ] **Q9.4 No crate and no PHP package has a README.** (agent:
      `lunarlight-architect`, M) `crates/*/README.md` (none but
      `lunarlight-arch`), `packages/php/*/README.md` (none). crates.io and
      Packagist show a README as the package's page, and the TS packages
      have one each. Change: a README per crate (from its crate doc, through
      a check that the two agree) and per PHP package, and a test that
      every publishable package has one.
- [ ] **Q9.5 AGENTS.md, TODO.md and cliff.toml describe a pull request
      per package.** **(owner)** (agent: `lunarlight-architect`, S)
      `AGENTS.md:39`, `TODO.md:7`, `cliff.toml:1`. The work lands as signed
      atomic commits on `main` through `.planning/internal/commit.sh`, so
      the "one PR, one worktree" rule and the changelog "one squash commit
      per pull request" describe something else. Question: write the
      commit flow into AGENTS.md and cliff.toml, or keep pull requests as
      the rule? Recommended: the commit flow, with `git-cliff` grouping by
      scope.
- [ ] **Q9.6 Small wording.** (agent: `lunarlight-architect`, S)
      `SPEC.md:328` says "Rust only for now"; SPEC 3 (`SPEC.md:657`) names
      three workflows of six. Change: "Rust only; `vectors/json/` holds…",
      and the six workflows.

### Q10 Build and CI

- [ ] **Q10.1 A push to `main` is mutated by no one and checked for its
      vectors by no one.** (agent: `lunarlight-architect`, M)
      `.github/workflows/ci.yml:654`, `.github/workflows/ci.yml:530`. Both
      jobs assume a pull request mutated the diff and ran
      `vectors-touched.sh`, but work reaches `main` by push, so a surviving
      mutant waits for the nightly run and a missed vector for nobody.
      Change: on a push, mutate `github.event.before..github.sha` and run
      `vectors-touched.sh` against `github.event.before`.
- [ ] **Q10.2 shellcheck reads a hand list.** (agent:
      `lunarlight-architect`, S) `justfile:125`, `.github/workflows/ci.yml:645`.
      `bindings/php/vectors.sh`, `bindings/wasm/vectors.sh` and
      `bindings/wasm/build.sh` are not in it. Change: every tracked `*.sh`
      (`git ls-files '*.sh'`), in both places.
- [ ] **Q10.3 `just ci` leaves out the vectors rule.** (agent:
      `lunarlight-architect`, S) `justfile:19`, `justfile:216`. A change that
      breaks rule 4 passes `just ci` and fails only in CI. Change: `ci` runs
      `vectors-touched` against `origin/main`.

### Q11 Decided follow-ups

- [ ] **Egress shares its own checks.** (agent: `lunarlight-extractor`, S) The
      "held to addresses, the host looks names up itself" refusal in
      `lunarlight-egress-fetch` `limits.rs` and `lunarlight-egress-spin`
      `asked.rs` moves into `lunarlight-egress`; `hosts.rs` and `origins.rs`
      read an allow-list entry one way; an origin is written to text in one
      place (it is written in `redirect.rs`, `destination.rs` and
      `origins.rs`); the duration-to-host-unit conversion of fetch and spin is shared.
- [ ] **Readers share their error shape.** (agent: `lunarlight-extractor`, M)
      `json`, `markdown` and `xml` word `Exceeded { Bytes, Depth }` alike and
      repeat the `Kind` paragraph and the `kind()`/`at()`/`Debug` pattern: one
      shape in `lunarlight-lines`, done with Q2.1.
- [ ] **Test helpers live in testkit.** (agent: `lunarlight-extractor`, S) The
      test-only `sendable` helper (doctor `check.rs`, `report.rs`; http
      `port/tests.rs`; clock `timer.rs`; store `kv/tests.rs`, `sql/tests.rs`;
      pace `testing.rs`) and pace's `all` join move to testkit. The withholder's
      5,271 answer lines are written once by the TS `expect.ts` and read by
      both the PHP and TS tests.
- [ ] **The TS hand-off and the token check are shared.** (agent:
      `lunarlight-bindings`, S) The `useWasm`, matching and error-translation
      code of the redact, webhook and statement packages moves into
      `packages/ts/tools` (fixing Q7.2's race and silent refusal on the way);
      the token-character check of cassette `read.rs` and http `field.rs`
      lives in http.
- [ ] **`pace` owns retrying.** (agent: `lunarlight-extractor`, S)
      `lunarlight-problem`'s retry policy goes; `problem` keeps the wording of
      a failure that survived its retries and takes the counts it states as
      plain numbers (problem is L1 and cannot depend on pace). "Times" means
      one thing everywhere.
- [ ] **Rust's answer wins where the wasm path and pure TS differ.** (agent:
      `lunarlight-bindings`, M) A report's rule order, an object reached
      twice, `toJSON` under a key, the kind `known`, `longestLine` in whole
      bytes, and token years outside ±9999 each get a vector; pure TS and PHP
      change to Rust's answer, and Rust changes first only where it is plainly
      wrong.
- [ ] **cassette writes through `lunarlight-json`.** (agent:
      `lunarlight-extractor`, M) json gets an option to quote strings plainly,
      as serde_json writes them; cassette moves onto it with format v1
      unchanged byte for byte.
- [ ] **Measure `wasm-opt -Oz`.** (agent: `lunarlight-bindings`, S) On the
      redact, webhook and statement builds; binaryen joins the build and CI
      only if the saving matters, and the budgets follow.
- [ ] **`Clashing` names four places.** (agent: `lunarlight-extractor`, S) Its
      message and `problem`'s to-do list three ways a secret is given; with
      `EnvSecrets::holding` there are four.

- [ ] **One reader of `Authorization`, case-insensitive.** (agent:
      `lunarlight-webhook`, M) Webhook rows with a `Bearer` or `Basic`
      prefix, `openid`'s bearer token and the ID-token check each read the
      header their own way. One reader of `Authorization` credentials goes
      into `lunarlight-http` beside the challenge parser, the scheme word is
      matched without regard to case (RFC 9110), and the webhook vectors gain
      cases written `bearer` and `BASIC`, in every language.

- [ ] **Guard markdown-rs's crash.** (agent: `lunarlight-extractor`, M) First
      in line: `parse("1. ~~~\n-")` ends the process inside markdown-rs 1.0.0
      (an `unreachable!` in `to_mdast.rs`), which a wasm host cannot catch. It
      happens where a list item holds a fenced code block or an HTML block of
      kinds 1 to 5 still open where the item ends, and an item of the other
      list kind at a lower indent ends it. A line scan flags the candidates,
      `markdown::to_html` with the same constructs shows whether the generated
      lists nest, and `parse_as` refuses the rest with a kind of its own, with
      unit tests, vectors and a fuzz seed. The sentence in `parse.rs` that no
      Markdown is refused for its syntax changes with it. A minimal upstream
      issue is drafted for the owner, and posted only on the owner's yes.
- [ ] **One crypto stack.** (agent: `lunarlight-extractor`, M) `webhook`
      reads and checks its keys through `lunarlight-crypto` (JWK and RSA in
      `openid.rs`, Ed25519 and HMAC in `check.rs`, `key_bytes` in
      `delivery.rs`). A pure-Rust RustCrypto adapter of the crypto ports
      builds for every wasm target, and `cargo deny` passes with no
      duplicate left unexplained: the right end state for `ring`'s
      getrandom and windows-sys duplicates is decided by the work itself,
      and the owner is asked only if it changes public API. Ed25519 is
      checked strictly (small-order keys and non-canonical points refused)
      in every language, with vectors for the edges.
- [ ] **crypto gains its vectors, its twins and two readers.** (agent:
      `lunarlight-bindings` for the twins, `lunarlight-extractor` for Rust, M)
      `vectors/crypto/` holds key round trips, signing and verifying, and the
      sealed form; PHP (sodium, openssl) and TS (Web Crypto) read keys and
      seal and open the same way, handing off to Rust where it loads. Rust
      gains SEC1 `EC PRIVATE KEY` PEM and ECDSA signatures converted between
      DER and fixed length.
- [ ] **The ID-token check takes every algorithm crypto names.** (agent:
      `lunarlight-webhook`, M) RS256/384/512, PS256/384/512, ES256/384 and
      EdDSA, and `at_hash`/`c_hash` checked where a token carries them, with
      vectors in every language and a fuzz target `webhook_id_token`.
- [ ] **webhook takes the time through the Clock port.** (agent:
      `lunarlight-webhook`, M) Every check that takes `now: Timestamp` takes
      `&impl Clock`, as `openid::Rules::check` does; the twins and the wasm
      glue follow, and the crate doc says who reads the clock.
- [ ] **More shared helpers.** (agent: `lunarlight-extractor`, S) One lenient
      RFC 2822 date reader in http for `http::date` and `feed`; one URL helper
      in http for joining against a base and stripping credentials (egress
      `destination.rs`, feed `link.rs`), with `secret`'s string forms on top;
      one percent-encoder (aws `canonical.rs`, cassette `leak.rs`, markdown
      `chat/escape.rs`); one glob matcher for webhook's claim patterns and the
      others; the `[REDACTED]` marker pinned by `vectors/secret/`; the
      xorshift `Draw`, the poll-once `ready` and the hex helpers of the tests
      in testkit.
- [ ] **Credential words may name a secret.** (agent: `lunarlight-architect`,
      S) The arch rule on credential words in names lets a field or variant
      carry one when its type is `Secret` or `SecretText`, or when it holds no
      data; a plain string is still refused.
- [ ] **aws runs the whole published suite.** (agent: `lunarlight-extractor`,
      S) A `.gitleaks.toml` allowlist for `vectors/aws/sign/suite/` alone, with
      its reason, and the two session-token cases join the vectors.
- [ ] **aws presigns.** (agent: `lunarlight-extractor`, M) Query-string
      signing with an expiry, held by AWS's published presign cases.
- [ ] **redact's patterns mean one thing everywhere.** (agent:
      `lunarlight-extractor`, M) Rust refuses exactly the syntax the pure PHP
      and TS refuse (the list in `packages/ts/redact/README.md`), with vectors.
- [ ] **locale refuses text that is not UTF-8.** (agent:
      `lunarlight-extractor`, S) In every language and on every path, with a
      kind of its own and vectors.
- [ ] **`Languages::shortened` in Rust.** (agent: `lunarlight-extractor`, S)
      lunarlight-locale gains the public function, with vectors, and PHP and
      TS hand it off.
- [ ] **A contract for messageformat's functions.** (agent:
      `lunarlight-bindings`, M) **(owner)** The PHP extension's callback shape
      (null, an error name, or `{value, options, text | text_error, chooses,
      direction, errors}`) is not taken as it is: a cleaner contract is
      proposed to the owner, and every binding follows the one chosen.
- [ ] **Twins for json's canonical form, structured fields and
      signatures.** (agent: `lunarlight-bindings`, L) PHP and TS read and
      write them as Rust does, held by the same vectors, handing off to Rust
      where it loads; after crypto's twins.

---

## P8 — What the projects that build on Lunarlight need next (agent: per item)

Each item has at least two users among the projects that build on
Lunarlight, or one project that writes it in several languages. The first
two items come before the first push; the rest are taken as agents free up,
in the order below, side by side where their files are disjoint.

- [ ] **P8.1 Shared dependencies at the versions the users hold.** (agent:
      `lunarlight-architect`, M) `jiff` 1.0, `reqwest` 0.13 (in
      `egress-reqwest`, which lets a user drop its `hyper-util` pin) and
      `base64` 0.23, across every workspace, with `cargo deny` clean and the
      sentence in SPEC that holds `jiff` at 0.2 replaced by the rule: the
      shared dependencies follow the versions the users hold.
- [ ] **P8.2 Vectors an outside implementation can run.** (agent:
      `lunarlight-architect`, M) `vectors/README.md` states the format and a
      small runner contract precisely enough that a project's own code in
      any language can be held to the same answers without depending on a
      Lunarlight package.
- [ ] **P8.3 `messageformat`: gettext `Plural-Forms`.** (agent:
      `lunarlight-extractor`, M) Read and evaluate the C expression of a
      `Plural-Forms` header within bounds, and map `msgstr[n]` to CLDR
      categories, with vectors.
- [ ] **P8.4 Paths and globs.** (agent: `lunarlight-extractor`, M) A public
      L0 glob component (`*`, `**`, `?`, a path kept below its root), with
      vectors, which webhook's claim patterns use (it is Q11's "one glob
      matcher"); and path templates in `http` (`/x/{id}`: check, match, name
      the parameters, fill with encoding, stays under a base), which
      `cassette`'s matching uses.
- [ ] **P8.5 `redact`: a public leak gate.** (agent: `lunarlight-extractor`,
      M) Cassette's gate made public with a proof type for checked text; a
      known value found in every encoding (as written, URL, form, JSON, the
      base64 forms); values learned while the process runs, with an expiry
      through `Clock` and a cap; matching of recorded bodies by shape, with
      the first difference as a JSON Pointer. Cassette v1 stays as frozen.
- [ ] **P8.6 `http` and `json` values.** (agent: `lunarlight-extractor`, M)
      Cookies (RFC 6265); a JSON call helper whose failure quotes a withheld
      excerpt; `Idempotency-Key`; media types; path-segment encoding;
      `Unreachable { attempts, connected }`, retried only when no connection
      was made; JSON Pointer (RFC 6901) in `json`.
- [ ] **P8.7 What other copies hold that ours lack.** (agent:
      `lunarlight-extractor`, M) `problem`: severity, a cause chain,
      `retry_after`, the same problem folded with a count, an exit code per
      code, retired codes. `secret::withheld`: a `name: value` pair withheld
      only where the name is spelled like a field or the value is one word,
      its own marker skipped, a caller's allow-list. `egress`: the fuller
      list of special-purpose address ranges, the IPv4 inside `::/96` and
      both Teredo addresses, a zone id handed to the resolver. `testkit`:
      fakes that stay silent, hang, answer late, or never connect.
- [ ] **P8.8 `sse`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) Server-Sent Events as WHATWG defines them:
      a bounded parser (line ends, `id`, `retry`, the NUL rule), a writer,
      and the reconnect state, with vectors and PHP and TS twins.
- [ ] **P8.9 `version`.** (agent: `lunarlight-extractor`, M) SemVer,
      Composer and PEP 440 versions read and ordered, image tags, an answer
      for "cannot tell", and the size of a step, with vectors.
- [ ] **P8.10 Retrying in PHP and TS.** (agent: `lunarlight-bindings`, M)
      `Retry-After`, backoff and one deadline as `pace` and `http` answer
      them, held by vectors.
- [ ] **P8.11 `doctor` renderers.** (agent: `lunarlight-extractor`, S)
      Markdown for a CI step summary, SARIF and GitLab Code Quality, in
      every language, with vectors.
- [ ] **P8.12 OAuth 2.0 token grants.** (agent: `lunarlight-extractor`, M)
      Requests as values and answers read: client credentials, refresh,
      JWT-bearer, a federated client assertion and token exchange, a token
      held until shortly before it expires; then the authorization code with
      PKCE and OIDC discovery. Vendor addresses stay with the caller.
- [ ] **P8.13 CODEOWNERS.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) The file as GitHub, GitLab and Forgejo read
      it, the owners of a path, and each skipped line with its reason, on
      P8.4's globs, with vectors and a PHP twin.
- [ ] **P8.14 CI environments and webhook sending.** (agent:
      `lunarlight-extractor`, M) Which CI a map of variables describes
      (commit, ref, default branch, pull request, fork); workflow commands
      written safely (annotations, masks, outputs, step summary, a line that
      starts no command); and webhook's sending side: a body signed under a
      scheme, held by the vectors that verify it.
- [ ] **P8.15 Editing files other programs own.** (agent:
      `lunarlight-extractor`, L) A value set in YAML keeping its comments (on
      P7.5), an INI reader and editor (Qt-style keys), `.env` files with
      Compose's quoting, a value at a dotted path in any of them, and
      regions marked as ours.
- [ ] **P8.16 `files`.** (agent: `lunarlight-extractor`, M) Rust only,
      behind a port: a path joined below a directory, nothing followed
      through a link, an atomic owner-only write.
- [ ] **P8.17 `codegen`.** (agent: `lunarlight-extractor`, M) Identifier
      casing, reserved words and string literals per language, and an
      indenting writer with doc comments, with vectors.
- [ ] **P8.18 OCI Distribution and forge clients.** (agent:
      `lunarlight-extractor`, L) Requests as values: an OCI registry (token
      challenge, tags, manifests, blobs, pushing an artifact), and GitHub,
      GitLab and Forgejo (issues, pull requests, commits, releases), each
      held by cassettes.
- [ ] **P8.19 `schedule` and Web Push.** (agent: `lunarlight-extractor`, M)
      Cron and quiet hours with their fire times in a zone across daylight
      saving; Web Push sealing (RFC 8291 over RFC 8188) through a
      key-agreement port in `crypto`, held by the RFC's vectors.

---

## Release 0.1.0 (agent: `lunarlight-architect`)

- [ ] All P0–P4 boxes ticked except P2.6, vectors green in five implementations, fuzzers
      run 1h each without a finding.
- [ ] Flip `publish = true`, publish crates, Packagist and npm, tag `v0.1.0`,
      and announce it.
