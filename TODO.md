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

## Release 0.1.0 (agent: `lunarlight-architect`)

- [ ] All P0–P4 boxes ticked, vectors green in five implementations, fuzzers
      run 1h each without a finding.
- [ ] Flip `publish = true`, publish crates, Packagist and npm, tag `v0.1.0`,
      and announce it.
