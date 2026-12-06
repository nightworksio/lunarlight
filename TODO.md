# Lunarlight — TODO

The one working list. Each work package names the agent that owns it (defined
in `.claude/agents/`), what it reads first, what it must deliver, and when it
counts as done. Read `SPEC.md` and `AGENTS.md` before any package.

Order: **P0 runs first and alone.** After that, packages in the same phase can
run in parallel in separate worktrees. One PR per package. Tick the box in the
same PR.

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
      description, with vectors.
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

## Q — Quality and architecture (agent: per item)

What a review of the committed code asks to change, from the architecture
down to names. Each item gives where (`path:line`), what is wrong and why it
matters, the change, the agent that owns it and a size (S, M or L). An item
marked **(owner)** changes a public API or waits on the owner's choice. Each
group is in order of impact.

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
      users and not others'. This sharpens the open item on the `kind()`,
      `at()` and `Debug` pattern. Question: which convention? Recommended:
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

---

## Release 0.1.0 (agent: `lunarlight-architect`)

- [ ] All P0–P4 boxes ticked, vectors green in five implementations, fuzzers
      run 1h each without a finding.
- [ ] Flip `publish = true`, publish crates, Packagist and npm, tag `v0.1.0`,
      and announce it.
