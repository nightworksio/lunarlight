# Lunarlight — TODO

The one working list. Each work package names the agent that owns it (defined
in `.claude/agents/`), what it reads first, what it must deliver, and when it
counts as done. Read `SPEC.md` and `AGENTS.md` before any package.

Order: **P0 runs first and alone.** After that, packages in the same phase can
run in parallel in separate worktrees. One PR per package. Tick the box in the
same PR.

Source paths are relative to `~/Development`.

---

## P0 — Skeleton (agent: `lunarlight-architect`)

- [x] **P0.1 Workspace.** `Cargo.toml` (resolver 3, edition 2024, MSRV 1.95,
      `publish = false`, all deps in `[workspace.dependencies]` only, as Lemonfiber
      does). Copy and adapt `deny.toml`, `clippy.toml`, `rustfmt.toml`,
      `cliff.toml`, `typos.toml`, `lychee.toml`, `rust-toolchain.toml` from
      `nightworksio/herald`. A `justfile` with `ci`, `test` (nextest), `wasm`,
      `vectors`, `fuzz`, `coverage`.
- [x] **P0.2 Licence.** Copy `beatrax-app/beatrax/LICENSE` (Hippocratic 3.0)
      to `LICENSE.md`. Write `NOTICE.md` adapting `beatrax-app/beatrax/NOTICE.md`
      (source-available, not OSI). Add `SECURITY.md`, `CONTRIBUTING.md`,
      `CODE_OF_CONDUCT.md` modelled on Herald's.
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
      Scorecard workflows as in Herald.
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

Each package: lift from the named sources, generalise away the project names,
keep the doc-comment style (every item says *why*), add tests, and in the PR
write a "differences from the sources" table.

- [ ] **P1.1 `secret`.** From `nightworksio/herald/crates/herald-ports/src/secret.rs`,
      `herald-environment/src/lib.rs`, `lemonfiber/lemonfiber/crates/lemonfiber-error/src/withheld*`.
      `Secret<T>`, `SecretText`, `REDACTED`, the `Secrets` port, `EnvSecrets`
      with a caller-named secrets-dir variable, `zeroize`. Test that no `Debug`,
      `Display` or `Serialize` of any type here prints a value.
- [x] **P1.2 `clock` + `rand`.** From `herald-ports/src/{clock,timer}.rs`,
      `lemonfiber-ports/src/{time,random}.rs`.
- [ ] **P1.3 `http`.** Merge `herald-ports/src/http.rs` and
      `lemonfiber-ports/src/http.rs` as SPEC §2.2 L1 says. Generate the `DynHttp`
      wrapper as `herald-ports/src/erased.rs` does.
- [ ] **P1.4 `problem`.** From `lemonfiber/lemonfiber/crates/lemonfiber-error/`.
      The `codes!` macro moves to the caller (no built-in codes). RFC 9457
      serialisation. Index generator behind a `index` feature + bin. A
      `problem` feature on `http` for its error conversion. The conversion of
      `secret`'s error lives in `problem` itself: `problem` depends on
      `secret`, so the reverse edge would be a cycle (SPEC 2.1, principle 5).

---

## P2 — Engines (three agents in parallel)

- [ ] **P2.1 `redact`** (agent: `lunarlight-extractor`). Sources:
      `beatrax-app/beatrax/Modules/DevMode/Internal/Logging/RedactSecretsProcessor.php`,
      `…/Support/RedactedText.php`, `…/Services/OAuthScrubSet.php`, every test in
      `Modules/DevMode/tests` with Redact/Scrub/Secret in its name (turn each into a
      vector), `herald-testing/src/scrub*`. Deliver key, shape and known-value
      rules, `Stream` with the chunk-boundary hold-back, the report, and a
      **must-not-match corpus** of at least 200 ordinary lines (English + Dutch,
      Beatrax narrative lines, log lines from Herald/Lemonfiber). Fuzz target.
- [ ] **P2.2 `webhook`** (agent: `lunarlight-webhook`). Generic HMAC,
      Standard Webhooks, then the first-wave vendors in SPEC §2.2. Then read
      every Euclid integration that verifies signatures
      (`conversiemeester/euclid/packages/integrations/*/src/{webhook,sign,*}.ts`:
      at least `planning-vplan`, `lead-ads` (Meta/LinkedIn/Google),
      `google-forms` (Pub/Sub OIDC), `stay-smoobu`, `mailing-mailchimp`,
      `stay-beds24`, `ticketing-weeztix`, `ticketing-eventbrite`, `zapier`,
      `automation-inbound`) and add each vendor with vectors taken from its tests.
      Write `.docs/webhook-vendors.md`: vendor, scheme, source of the vectors.
      Fuzz target.
- [ ] **P2.3 `statement`** (agent: `lunarlight-statement`). Port
      `beatrax-app/beatrax/Modules/Ingestion/Internal/Adapters/{Banking,Csv,Paypal}`
      and `Modules/Import/Internal/Detectors` to Rust (not ICS PDF; that stays
      in Beatrax for now). Every Beatrax fixture for these adapters becomes a
      vector, anonymised through `redact` and the rebaser. Add CODA. Self-check,
      ceilings, `detect`. Fuzz each reader.

---

## P3 — Edges and proof (parallel)

- [ ] **P3.1 `egress` + `egress-reqwest`** (agent: `lunarlight-extractor`).
      Sources: `herald-ports/src/outbound.rs`, herald's native HTTP adapter (find
      it under `crates/herald-native`), `lemonfiber-outward`, `lemonfiber-pinned`.
      Port Lemonfiber's outward tests and literal-spelling tests wholesale.
- [ ] **P3.2 `egress-fetch` + `egress-spin`** (agent: `lunarlight-extractor`).
      Sources: `herald-wasm`, `herald-spin`. Note the limits honestly: Workers
      fetch cannot pin addresses or certificates, so `outward` there classifies
      the literal host only and the doc says so.
- [ ] **P3.3 `testkit`** (agent: `lunarlight-extractor`). Fakes for every
      port so far. The conformance harness, built so
      `herald-testing/src/conformance*` could be rewritten on top of it (prove
      it with a spike branch in Herald, not merged).
- [ ] **P3.4 `cassette`** (agent: `lunarlight-extractor`). From
      `herald-testing/src/fixture*` + `scrub*`. Format + JSON Schema in
      `schemas/cassette.schema.json`, `Recorder` with the leak gate, `Replay`
      with strict mode, `Ids`. **Kepler depends on this format, so freeze v1
      of the schema in this PR** and get it reviewed before merging.
- [ ] **P3.5 `doctor`** (agent: `lunarlight-extractor`). From
      `nightworksio/herald/herald-doctor.schema.json` and the doctor command.
      Schema in `schemas/doctor-report.schema.json`, and the three renderers.

---

## P4 — Bindings (agent: `lunarlight-bindings`)

- [ ] **P4.1 PHP polyfills** for redact, webhook, statement, cassette, doctor,
      problem under `packages/php/`, passing the vectors. The redact package
      ships a Monolog processor that can replace Beatrax's
      `RedactSecretsProcessor` one-for-one (same keys, same replacement string).
      The webhook package ships a PSR-15 middleware.
- [ ] **P4.2 `ext-lunarlight`** with ext-php-rs, features per component,
      delegation from the polyfills behind a version check, `// SAFETY:` on every
      unsafe block, PIE metadata. CI builds it on PHP 8.4 and 8.5 (Linux + macOS)
      and runs the vectors through it. Benchmark against the polyfill and put
      the numbers in the README.
- [x] **P4.3 Check the NativePHP constraint.** Find out whether NativePHP
      desktop and mobile can load `ext-lunarlight`. Write the answer and its
      evidence in `.docs/nativephp.md`. If mobile cannot, Beatrax mobile uses
      the polyfill only, and that is fine.
- [ ] **P4.4 TS packages + wasm** for webhook, redact, cassette, doctor,
      problem under `packages/ts/` and `bindings/wasm`. WebCrypto in the pure-TS
      webhook package. Size budget enforced in CI. A test that runs the packages
      inside `workerd` (Miniflare), because Euclid runs there.

---

## P5 — Adoption spikes (agent: `lunarlight-adopter`; one PR per target repo, opened as draft)

- [ ] **P5.1 Beatrax**: swap `RedactSecretsProcessor` for
      `nightworksio/lunarlight-redact`. All existing DevMode tests must pass unchanged.
- [ ] **P5.2 Euclid**: move two integrations' signature checks (one HMAC, one
      OIDC) to `@nightworksio/lunarlight-webhook`. Euclid's existing tests pass
      unchanged.
- [ ] **P5.3 Lemonfiber**: replace `lemonfiber-outward` + `lemonfiber-pinned`
      with `lunarlight-egress`. Every outward test still passes.
- [ ] **P5.4 Herald**: replace `herald-environment`'s secrets and
      `herald-testing`'s fixture/scrub with `lunarlight-secret` +
      `lunarlight-cassette`.

Each spike ends with a short report in `.docs/adoption/<project>.md`: what
dropped in, what had to change, what became a new vector.

---

## Release 0.1.0 (agent: `lunarlight-architect`)

- [ ] All P0–P4 boxes ticked, vectors green in five implementations, fuzzers
      run 1h each without a finding.
- [ ] Flip `publish = true`, publish crates, Packagist and npm, tag `v0.1.0`,
      and let Herald announce it.
