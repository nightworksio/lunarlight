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

- [x] **P0.1 Workspace.** The workspace manifest, the tool configurations and the `justfile`.
- [x] **P0.2 Licence.** `LICENSE.md`, `NOTICE.md`, `SECURITY.md`, `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`.
- [x] **P0.3 Empty component crates** for every crate in SPEC §3.
- [x] **P0.4 `lunarlight-arch`**, the tests of the rules in SPEC §2.1.
- [x] **P0.5 CI**, with the CodeQL and Scorecard workflows.
- [x] **P0.6 Vectors runner**, and the vector format in `vectors/README.md`.
- [x] **P0.7 `.docs/adr/`**, ADR-0001 to ADR-0004.

---

## P1 — Base and values (agent: `lunarlight-extractor`)

Each package: lift from its sources, generalise away the project names,
keep the doc-comment style (every item says *why*), and add tests.

- [x] **P1.1 `secret`.** `Secret<T>`, `SecretText`, the `Secrets` port and `EnvSecrets`.
- [x] **P1.2 `clock` + `rand`.** The ports, and the host's own clock and generator.
- [x] **P1.3 `http`.** The values and the `Http` port, with the `DynHttp` wrapper.
- [x] **P1.4 `problem`.** `codes!`, RFC 9457, the index generator, and `http`'s `problem` feature.
- [x] **P1.5 `locale`.** Language tags, RFC 4647 matching, fallback chains and `Accept-Language`.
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

- [x] **P2.1 `redact`** (agent: `lunarlight-extractor`). Key, shape and known-value rules, `Stream`, the report and the must-not-match corpus.
- [x] **P2.2 `webhook`** (agent: `lunarlight-webhook`). Generic HMAC, Standard Webhooks and both waves of vendors, with `.docs/webhook-vendors.md`.
- [x] **P2.3 `statement`** (agent: `lunarlight-statement`). CAMT.05x, MT940, CODA, PayPal CSV and bank CSV, with the self-check, ceilings and `detect`.
- [x] **P2.4 `messageformat`** (agent: `lunarlight-extractor`). MF1 and MF2 through one tree and one validator, and the plural rules of every locale.
- [x] **P2.5 `facts`** (agent: `lunarlight-extractor`). The model and its three languages, with vectors and a benchmark.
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

- [x] **P3.1 `egress` + `egress-reqwest`** (agent: `lunarlight-extractor`). The policy, the outward check, the pins and the reqwest adapter.
- [x] **P3.2 `egress-fetch` + `egress-spin`** (agent: `lunarlight-extractor`). Each with what its host cannot check written down.
- [x] **P3.3 `testkit`** (agent: `lunarlight-extractor`). Fakes for every port.
- [x] **P3.4 `cassette`** (agent: `lunarlight-extractor`). The format and its schema, `Recorder` with the leak gate, `Replay` and `Ids`.
- [x] **P3.5 `doctor`** (agent: `lunarlight-extractor`). The `Check` port, the report, its schema and the three renderers.
- [x] **P3.6 `store`** (agent: `lunarlight-extractor`). `Kv`, `Sql`, the migration runner, the conformance suites, SQLite, Postgres, D1 and Durable Objects.
- [x] **P3.7 `store`: Deno KV and DynamoDB** (agent: `lunarlight-extractor`). Each passes `kv_conformance()`.
- [x] **P3.9 `store`: Fastly KV** (agent: `lunarlight-extractor`). In a workspace of its own, passing `kv_conformance()`.
- [x] **P3.8 Freeze `cassette` v1.** Frozen by the owner.
- [x] **P3.10 `pace`** (agent: `lunarlight-extractor`). A token bucket and a run's budget over any `Http`.

---

## P4 — Bindings (agent: `lunarlight-bindings`)

- [ ] **P4.0 PHP is the extension alone.** (agent: `lunarlight-bindings`
      and `lunarlight-architect`, XL, after the P9 boxes) The owner's
      decision (2026-12-10): shared hosting and other hosts an application
      cannot add an extension to are out of scope, so the pure-PHP
      packages under `packages/php/` are retired and PHP applications use
      `ext-lunarlight`. Confirmed choices: the extension registers every
      `Lunarlight\…` class natively in Rust, so `use` lines do not change
      and public properties become methods; only what two carriers carry
      goes through `bindings/bridge`, the rest is wrapped over its crate;
      enums with methods get them through ext-php-rs, time-boxed, else a
      companion class; no pure-PHP fallback for anything, `Secret`
      included; one Composer package, `nightworksio/lunarlight`, with the
      stubs and the framework adapters, requiring `ext-lunarlight` at the
      same version; thread-safe Linux builds beside the others, Windows
      unbuilt; NativePHP desktop is unsupported on every system; NativePHP
      mobile reaches Rust through a plugin (P4.6). It starts once the P9
      boxes are built; until then no new pure-PHP code is written, a part
      lands in Rust, its vectors and its TypeScript twin, and a PHP package
      whose crate gains a vector kind it does not answer passes over that
      kind. The plan, with its order of work, is
      `.planning/internal/scratch/php-extension-only/PLAN.md`.
- [ ] **P4.6 A NativePHP plugin for phones.** (agent:
      `lunarlight-bindings`, L, after P4.0) Swift and Kotlin bridge
      functions over a C ABI to the Rust engines, built for iOS and
      Android, with the same `Lunarlight\…` classes in PHP and its own
      vectors runners. It carries `redact`, with a handler that redacts a
      batch of log lines in one call, and `secret` as a handle first.
      Its first spikes: the cost of one call on a device, and how a plugin
      links a prebuilt framework into NativePHP's generated project.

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
- [ ] **P4.5 The PHP packages for `messageformat` and `statement`.**
      Each passes its vectors, and hands its work to the extension through
      `nightworksio/lunarlight-bytes`'s version check. Both are in
      `packages/php/`, waiting for their batch.

---

## P5 — Adoption spikes (agent: `lunarlight-adopter`; draft PRs in the target repositories)

- [ ] **P5.1** to **P5.4**: one component adopted in each of four projects,
      whose existing tests pass unchanged. Which, and what each replaces, is
      in the internal note.

---

## P6 — More languages (agent: per item)

Starts when P4.1, P4.2 and P4.4 are ticked; the release does not wait for it.
The owner's choice: the languages come at the very end, after every other
package; the bridge (P6.1) is in the tree, and P6.2 onwards, the C ABI
among them, waits.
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
      The bridge and wasm on it are in the tree. Taken under the owner's
      rule of the best design before a release: the PHP extension moves
      onto the bridge too, a component at a time (messageformat, locale,
      statement, redact, webhook), and a port's error crosses the bridge
      as a snake_case kind and nothing else.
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

- [ ] **P9.31 `units`: durations and rates in words.** (agent:
      `lunarlight-extractor`, S) `250ms`, `45s`, `30m`, `12h`, `14d`, `2w`
      read and written in the largest whole unit, and a rate such as
      `5/min`, in the crate and its TS twin, with vectors; two consumers
      carry copies.
- [ ] **P9.32 `ip`: whether an address is public.** (agent:
      `lunarlight-extractor`, S) One answer, from IANA's registries, with a
      consumer's 61 addresses as vectors, in the crate and its TS twin;
      four consumers carry copies that disagree.
- [ ] **P9.33 `version`: dependency-bot titles.** (agent:
      `lunarlight-extractor`, S) "Bump X from A to B" and the other bots'
      forms read into a package and its two versions, at L1, in the crate
      and its TS twin, with vectors.
- [ ] **P9.34 A listing read back to where the last poll stopped.**
      (agent: `lunarlight-extractor`, M) Page stamps per item and a cursor
      holding validators (ETag, Last-Modified) and the ids seen, then stop,
      over `http`, which `forge`'s listings and `feed` both use, with
      vectors.
- [ ] **P9.35 `aws`: Secrets Manager.** (agent: `lunarlight-extractor`, S)
      `GetSecretValue` as a request value, signed by SigV4, and its answer
      read into named values, each a `Secret`; Rust only.
- [ ] **P9.36 `forge`: GraphQL requests.** (agent: `lunarlight-extractor`,
      M) GitHub's and GitLab's GraphQL: an owner's repositories in one
      query, merge-queue entries, their paging and the rate-limit answers
      `pace` reads, sans-IO, with vectors.
- [ ] **P9.37 A Durable Object store from a Worker.** (agent:
      `lunarlight-extractor`, M) `store-durable-object` reached from a
      Worker through a stub made in each request, the `Sql` port on the
      Worker side.
- [ ] **P9.38 AWS Lambda's HTTP payload 2.0.** (agent:
      `lunarlight-extractor`, S) A Function URL's or API Gateway v2's
      request and response values, cookies included; Rust only.
- [ ] **P9.39 `store`: a value split over numbered keys.** (agent:
      `lunarlight-extractor`, S) For a key-value store whose values are
      small (Akamai EdgeKV): one value written over numbered keys and read
      back whole, with a conformance test.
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
      adapter over Spin's key-value store, run in Spin in CI.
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
down to names. The items are each in a file of their own part, by number,
so `grep -rn 'Q4.6' TODO.md .docs/todo` finds any box:

- [Q0 to Q10](.docs/todo/quality.md): what the owner chose, then
  architecture, API, duplication, the five rules, cross-language parity,
  tests, performance and safety, dependencies, docs and style, and build
  and CI.
- [Q11, the decided follow-ups](.docs/todo/follow-ups.md).

---

## P8 — What the projects that build on Lunarlight need next (agent: per item)

Each item has at least two users among the projects that build on
Lunarlight, or one project that writes it in several languages. Several
copies inside one project earn a place too when they build on a component
Lunarlight has: they land as a module of that component, Rust only until
another language asks. The first two items come before the first push, and
P8.1 is taken now, ahead of every new component, because two projects wait
on it; the rest are taken as agents free up, in the order below, side by
side where their files are disjoint.

- [ ] **P8.1 Shared dependencies at the versions the users hold, and the
      licence by its id.** (agent: `lunarlight-architect`, M) `jiff` 1.0,
      `reqwest` 0.13 (in `egress-reqwest`, which lets a user drop its
      `hyper-util` pin), `base64` 0.23 and every other shared dependency
      at its current version, across every workspace, with `cargo deny`
      clean and the sentence in SPEC that holds `jiff` at 0.2 replaced by
      the rule: the shared dependencies follow the versions the users
      hold. Every manifest names the licence as
      `LicenseRef-Hippocratic-3.0`, as the PHP packages do, so a user's
      `cargo deny` takes a Lunarlight crate without a clarification of its
      own for each. The owner's choice: `oxc` moves to its latest release
      in the same package, with the MSRV raised to the one it needs.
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
      `cassette`'s matching uses. The owner's choices: character classes and
      escapes are options that are off by default, which P8.13 reads;
      a template's values are taken raw, and a helper that decodes them
      comes with P8.6.
- [ ] **P8.5 `redact`: a public leak gate.** (agent: `lunarlight-extractor`,
      M) Cassette's gate made public with a proof type for checked text; a
      known value found in every encoding (as written, URL, form, JSON, the
      base64 forms); values learned while the process runs, with an expiry
      through `Clock` and a cap; matching of recorded bodies by shape, with
      the first difference as a JSON Pointer; known values found without
      regard to case. Cassette v1 stays as frozen. The owner's choices:
      `Learned` is behind no feature, no value is let go before its time
      however many are held, a difference inside JSON held in a string is
      a list of pointers, and the `%20` form is one of redact's spellings.
      The PHP and TS twins carry all of it, and the extension and the
      module carry the gate, `Alike`, the spellings and `Learned`.
- [ ] **P8.6 `http` and `json` values.** (agent: `lunarlight-extractor`, M)
      Cookies (RFC 6265); a JSON call helper whose failure quotes a withheld
      excerpt; `Idempotency-Key`; media types; path-segment encoding;
      `Unreachable { attempts, connected }`, retried only when no connection
      was made; JSON Pointer (RFC 6901) in `json`; an inbound
      `Authorization` header read; the request-target in its normal form;
      and a media type's base value with its `+json` and `+xml` suffixes.
      Built in Rust, PHP and TS. The owner's choices: `pace` retries a
      repeatable request that never connected or broke, and not one that
      timed out; an `Idempotency-Key` is written bare and read bare or
      quoted; a JSON success with another media type is refused and one
      with none is read; and a cookie jar, still to build, keeps cookies
      per origin by default and per host as RFC 6265 has it on request;
      in origin mode a widening `Domain` keeps the cookie, held to the
      origin that set it, and the caller names the public suffixes. The
      jar is in the tree in every language.
      A media type is read strictly by default, as RFC 9110 writes it,
      with a lenient reading a caller may choose for peers that send
      unquoted parameters; activitypub and oci offer the choice.
- [ ] **P8.7 What other copies hold that ours lack.** (agent:
      `lunarlight-extractor`, M) `problem`: severity, a cause chain,
      `retry_after`, the same problem folded with a count, an exit code per
      code, retired codes. `secret::withheld`: a `name: value` pair withheld
      only where the name is spelled like a field or the value is one word,
      its own marker skipped, a caller's allow-list. `egress`: the fuller
      list of special-purpose address ranges, the IPv4 inside `::/96` and
      both Teredo addresses, a zone id handed to the resolver. `testkit`:
      fakes that stay silent, hang, answer late, or never connect. The
      owner's choices: the exit codes may change, and the cause is written
      in the problem document.
- [ ] **P8.8 `sse`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) Server-Sent Events as WHATWG defines them:
      a bounded parser (line ends, `id`, `retry`, the NUL rule), a writer,
      and the reconnect state, with vectors and PHP and TS twins.
- [ ] **P8.9 `version`.** (agent: `lunarlight-extractor`, M) SemVer,
      Composer and PEP 440 versions read and ordered, image tags, an answer
      for "cannot tell", and the size of a step, with vectors.
- [ ] **P8.10 Retrying in PHP and TS.** (agent: `lunarlight-bindings`, M)
      `Retry-After`, backoff and one deadline as `pace` and `http` answer
      them, held by vectors. Waits for P8.20. The `http`, `backoff` and
      `problem` packages read the waits and say how often to try; `pace`'s
      `Retrying` has no twin.
- [ ] **P8.11 `doctor` renderers.** (agent: `lunarlight-extractor`, S)
      Markdown for a CI step summary, SARIF and GitLab Code Quality, in
      every language, with vectors. The owner's choices: a finding's
      fingerprint includes what it says, and SARIF takes an optional
      `rooted_at`.
- [ ] **P8.12 OAuth 2.0 token grants.** (agent: `lunarlight-extractor`, M)
      Requests as values and answers read: client credentials, refresh,
      JWT-bearer, a federated client assertion and token exchange, a token
      held until shortly before it expires; then the authorization code with
      PKCE and OIDC discovery. Vendor addresses stay with the caller.
      The owner's choice: plain `http` to a host that is not this machine
      only behind an opt-in. The vendors module (the `vendors` feature,
      with the issuer of a tenant named by its id) and the PHP and TS
      twins are in the tree.
- [ ] **P8.13 CODEOWNERS.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) The file as GitHub, GitLab and Forgejo read
      it, the owners of a path, and each skipped line with its reason, on
      P8.4's globs, with vectors and a PHP twin. The owner's choices: it
      builds on `lunarlight-glob`; on GitHub a `]` without `[` is itself
      and a `\` skips its line; the default limits are 3 MiB, 4000 lines
      and 100 owners on a line; and it has a `problem` feature.
- [ ] **P8.14 CI environments and webhook sending.** (agent:
      `lunarlight-extractor`, M) Which CI a map of variables describes
      (commit, ref, default branch, pull request, fork); workflow commands
      written safely (annotations, masks, outputs, step summary, a line that
      starts no command); and webhook's sending side: a body signed under a
      scheme, held by the vectors that verify it. The owner's choices:
      Forgejo and Gitea are told by the variables their documentation
      names; `Shown` is a crate of its own; a stamped scheme's label is a
      parameter.
- [ ] **P8.15 Editing files other programs own.** (agent:
      `lunarlight-extractor`, L) A value set in YAML keeping its comments (on
      P7.5), an INI reader and editor (Qt-style keys), `.env` files with
      Compose's quoting, a value at a dotted path in any of them, regions
      marked as ours, a "this file is ours" marker that carries the SHA-256
      of the rest of the file, and a reader of the YAML subset that
      configuration files are written in. The owner's choices: the YAML
      edit is `yaml`'s and the rest is `lunarlight-config`, at L2;
      `yaml` itself is the bounded reader of configuration files, with an
      opt-in option that keeps a tagged scalar (`!secret name`) as
      written; `.env` is read as Compose reads it; a dotted path's first
      step is an INI section and the rest a Qt key joined by `\`; and an
      INI value is read in Qt's whole syntax, its escapes, lists and `@`
      types among it. The PHP and TS packages are in the tree.
- [ ] **P8.16 `files`.** (agent: `lunarlight-extractor`, M) Rust only,
      behind a port: a path joined below a directory, nothing followed
      through a link, an atomic owner-only write. The owner's choices:
      `Kept::OWNER` is skipped, not refused, on Windows and WASI; hard
      links are refused by default; `FakeFiles` in testkit holds the
      port's contract.
- [ ] **P8.17 `codegen`.** (agent: `lunarlight-extractor`, M) Identifier
      casing, reserved words and string literals per language, and an
      indenting writer with doc comments, with vectors. The owner's
      choices: a generated name is ASCII, any other character parting its
      words; one casing in every language (`HttpServer`); and Python is a
      language it writes for, beside Rust, TypeScript and PHP. The PHP and
      TS packages are in the tree.
- [ ] **P8.18 OCI Distribution and forge clients.** (agent:
      `lunarlight-extractor`, L) Requests as values: an OCI registry (token
      challenge, tags, manifests, blobs, pushing an artifact), and GitHub,
      GitLab and Forgejo (issues, pull requests, commits, releases), each
      held by cassettes. The OCI half is `lunarlight-oci`; the forge
      clients are `lunarlight-forge`, with PHP and TS packages, a base
      that is `https` unless the caller allows plain `http`, Forgejo's
      labels by id, a GitLab project by its number and a GitLab release
      that says whether it is upcoming. The owner's choices: a token is asked for
      only at the registry's origin or a trusted one, kept until shortly
      before its `expires_in` by the `Clock`, and a manifest is read by
      its body's media type first.
- [ ] **P8.19 `schedule` and Web Push.** (agent: `lunarlight-extractor`, M)
      Cron and quiet hours with their fire times in a zone across daylight
      saving; Web Push sealing (RFC 8291 over RFC 8188) through a
      key-agreement port in `crypto`, held by the RFC's vectors. Taken
      while the owner's answer is out: a time the clocks skip fires once,
      when they jump, and a time they repeat fires once, the first time;
      a day field that starts with `*` narrows nothing, as Vixie cron
      reads it; and push sealing is one port, `PushSealer`, beside
      `KeyAgreement`, as `Sealer` is. The PHP and TS packages are in the
      tree.
- [ ] **P8.20 `vectors/pace/`.** (agent: `lunarlight-extractor`, S)
      Rust's `pace` writes the answers of its retrying as vectors: when a
      request is sent again, how long it waits, the waits `Retry-After` and
      the rate-limit fields name, and the deadline. The jitter is
      deterministic in the vectors, so every language gives the same waits.
      P8.10 holds PHP and TS to them.
- [ ] **P8.21 Host names.** (agent: `lunarlight-extractor`, S) One strict
      DNS host-name grammar in `http`: labels as RFC 1123 and RFC 952 write
      them, the length bounds of a label and a name, IDNA A-labels taken as
      written, and a trailing dot read one way. `egress::hosts` uses it.
      The owner's choices: a rooted name equals the same name unrooted, a
      last label of `0x` and hex digits is refused, and a label with `--`
      is taken. Three egress boxes follow from it in Q11.
- [ ] **P8.22 HLS playlists.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) A bounded reader of RFC 8216 media and
      master playlists: attributes that are addresses, the case of tags,
      comments and `EXT-X-DEFINE`, with vectors, and PHP and TS twins after
      the Rust reader. The owner's choices: a byte order mark and a tab
      are refused, `EXT-X-DATERANGE` addresses are chosen by `CLASS`,
      lower-case hex is read, and `resolve` is `http`'s (Q11).
- [ ] **P8.23 `egress`: a pin list.** (agent: `lunarlight-extractor`, S)
      Pins read from a list, one per line, so that the old certificate and
      the new one both pass while a certificate is rotated.
- [ ] **P8.24 `mail`.** (agent: `lunarlight-extractor`, L) A message
      written as RFC 5322 writes one, with its addresses, encoded words,
      folding and a plain-text body with an HTML alternative, and a
      sans-IO SMTP dialogue (RFC 5321) that hands out the bytes to send and
      reads the replies, so it runs over any stream and against a
      recording, with vectors. Attachments and inline parts, and PHP and
      TS packages, are in the tree.
- [ ] **P8.25 Discord's Gateway and Slack's Socket Mode.** (agent:
      `lunarlight-extractor`, M) Each as a state machine that does no I/O:
      the greeting, the heartbeat, acknowledgements, resuming and
      reconnecting, the close codes that end a session, and the rate
      limit, with the WebSocket, the timer and the HTTP client left to the
      caller, with vectors. Its waits are `backoff`'s, at L0, and it has
      PHP and TS packages.
- [ ] **P8.26 ActivityPub.** (agent: `lunarlight-extractor`, M) The
      documents a server is found and known by (WebFinger, NodeInfo,
      actors), read within bounds as plain JSON; what an inbox checks of a
      delivery before anything reads it; and a delivery, a fetch and a
      discovery as requests sent by the caller's client, with vectors.
      It reads `Content-Digest` beside `Digest`, writes deliveries in
      `outbox`, and has PHP and TS packages that read keys through the
      `crypto` packages.
- [ ] **P8.27 Everything by default, a variant on request.** (agent:
      `lunarlight-architect`, M, ADR-0011) The `lunarlight` crate
      re-exports every component behind a feature of its short name, with
      one per layer and every adapter, all on by default; it builds for
      both wasm32 targets by its layers and by default. `lunarlight-arch`
      places it above the layers and fails a component it leaves out, a
      dependency that is not a component, and a component a binding
      carries but leaves out of its default or its layer's feature.
      `ext-lunarlight` and the module have layer features, `just ext` and
      `just wasm` build a variant and say where it is, and the release
      workflow attaches the default of each. The PHP guard run loads a
      variant without the package's component, and each single-engine
      module is refused by the other engines' TypeScript packages.
- [ ] **P8.28 A binding's twins land in its default.** (agent:
      `lunarlight-bindings`, S) Each component a binding gains, such as
      `locale` and `messageformat` in the module, is a feature in its
      default and in its layer's feature in the same commit, which the
      architecture test holds; the guard and the refusals of P8.27 cover
      it without a list being edited.

- [ ] **P8.29 `lunarlight-check`, the quality baseline for those who
      build on Lunarlight.** (agent: `lunarlight-architect`, L) One command
      that runs the tiers Lunarlight's own CI proves (smoke, test, a
      coverage floor, mutation of a change, fuzzing, the supply chain,
      secrets, vectors) on any CI `lunarlight-ci` reads, installs its tools
      from a checksummed list, and reports through `lunarlight-doctor`
      (Markdown, SARIF, GitLab Code Quality, after P8.11); with the leak
      gate of P8.5 over cassettes and P8.2's vectors over a project's own
      code. Wrappers: GitHub reusable workflows and composite actions first,
      which Lunarlight's own `ci.yml` calls, then Forgejo and GitLab; presets
      to extend (gitleaks, nextest, an npm and a Composer package of the
      tools' configs, a Renovate preset); fixture projects, with failing
      twins, that a workflow runs every wrapper over. The owner's choices:
      it is named `lunarlight-check` and versioned `check-vX` with the
      releases, and it is built from what Q14 proves on Lunarlight first.
      Phases 1 to 4 are in the tree: the kit's workflows, the fixture
      projects and their failing twins, the tools' pins in
      `.github/tools.json`, `lunarlight-check smoke`, and the mutants
      ledger. Still open: `lunarlight-check`'s other tiers (test,
      coverage, mutants, supply chain, secrets, vectors) as subcommands;
      publishing the check binary, with `.github/tools.json` packed inside
      it, under `check-vX` tags; the GitLab mirror and the Forgejo
      wrappers; typos pinned in `tools.json` rather than in the smoke
      action; and a ledger per package for PHP's Infection mutants, which
      stalls as Rust's did without one (in `packages/php/tools/run.sh`
      and `.github/scripts/php-shard.sh`).

---

## P9 — New components and modules (agent: per item)

Each item earns its place by P8's rule. Reef, a project that builds on
Lunarlight, asks for the first six in the order of its milestones, and they
are taken in that order; the shared helpers after them are taken as agents
free up, side by side where their files are disjoint. A new crate's row in
the architecture table lands with the crate.

- [ ] **P9.1 Placeholders in every catalog syntax.** (agent:
      `lunarlight-extractor`, M) A module of `messageformat` (L2), Rust
      only, for Reef's R2.3: a message read as its text and its
      placeholders, each with its syntax and its bytes, for ICU and MF2
      through the parser `messageformat` has, Laravel's `:name`,
      Mustache's `{{name}}`, i18next's `{{name}}` and `$t(key)`,
      vue-i18n's `{name}` and `@:key`, printf's `%s` and `%1$s`, Android's
      `%1$s`, Apple's `%@`, `%lld` and `%#@name@`, Python's `%` operator
      (`%(name)s`) and its `str.format` (`{name}`), so that a check holds a translation's
      placeholders to its source's as a multiset. The owner's choices:
      three copies in one project earn it a place because they build on
      `messageformat`, and it is Rust only until another language asks;
      `compare` counts placeholders as a multiset and reports a different
      count as `other_count`; printf reads `50% off` as C does (`% o`); a
      message that does not parse as ICU or MF2 is refused with the
      parser's error; an unterminated form is refused, and a stray `@` in
      vue-i18n is text; Android's syntax is read as aapt2 reads it; and
      printf's argument holes and whether a size fits its conversion are
      left to a catalog linter. Symfony's `%name%`, i18next's own
      delimiters, Handlebars' `\{{` and `{{~`, vue-i18n's `@:(key)` and
      Unicode digits as Python positions are added when someone asks.
      The hard part: printf's grammar (positions, flags, `%%`), Laravel's
      `:name` beside a colon in prose, and each placeholder's bytes exact,
      so that a writer can put it back.
- [ ] **P9.2 `llm`: requests to language models that answer to a JSON
      schema.** (agent: `lunarlight-extractor`, M) A new L2 component,
      Rust only and sans-IO, for Reef's R3.3: a request that asks a model
      for an answer within a JSON schema, as a value over `http` with its
      key a `Secret`, for Anthropic's Messages, OpenAI's Responses, the
      chat completions that compatible servers speak, Gemini and Bedrock's
      Converse; and each answer read within a cap as an answer, a refusal,
      a cut-off, an error status or a body that cannot be read, with the
      usage the service counted. Prompts, batching and what the answer
      means stay with the caller; its shape is checked here against the
      schema, since not every provider's strict mode holds. The owner's
      choices: two projects ask for it, so it is taken; a temperature a
      provider's API version refuses is refused as `unsupported`, never
      dropped. The hard part: each vendor's own dialect
      of JSON Schema (a strict mode that refuses some keywords, limits on
      `$ref`), API versions in headers, a model id that is never a
      default, a body that may echo the prompt so that a failure quotes it
      withheld, and Bedrock's signature, which is `aws`'s, in the same
      layer, so the caller signs that request.
- [ ] **P9.3 Files on a branch, a store in one, and CI state.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, L) For Reef's
      R3.5 and R4.3. `forge` (L2) gains branch file writes for GitHub,
      GitLab and Forgejo as sans-IO requests: a file read with its blob
      sha, and written or replaced naming the sha it replaces, which is
      the compare-and-set. Built with it, the CI state that
      `lunarlight-check` also wants: a commit's checks, the checks a
      branch requires, and a pull request's comment found by a hidden
      marker and kept up to date. The PHP and TS packages of `forge` carry
      all of it. A new L3 adapter, `store-forge`, Rust only, keeps the
      `Kv` port in a branch over those requests and passes
      `kv_conformance()`. The owner's choices: one adapter for the three
      forges, and the CI-state reads in the same package; each stored
      file carries, beside its value, a write stamp no earlier value had
      (a count or a random id), and the adapter's compare-and-set
      compares stamps, not blob shas. Done when, beside the rest, SPEC's
      L3 sentence that a git branch is no backend says that a branch is
      one on that condition. The hard part: a blob sha is the hash of
      the content, so a value written back carries the sha it had
      before, which is why the stamp is needed; GitLab compares by the
      last commit id, not by a blob sha; a tree listing is cut short;
      and a branch's required checks come from rulesets and from classic
      protection, which overlap.
      Confirmed (2026-12-09): a 400 on a GitLab or Forgejo write reads as
      a conflict, and `store-forge` checks the branch is there before it
      writes; GitHub's several-file commits write each file as 100644;
      a sticky comment whose marker is not found within the listing
      limits is posted anew.
      `store-forge` retries a refused write at once, at most five times,
      and escapes every byte of a key but `a-z 0-9 - _`, capitals
      included, so a checkout is right on any file system.
- [ ] **P9.4 `token`: short signed tokens.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L2
      component with PHP and TS twins, for Reef's R5.2 and four other
      projects in three languages: a magic link, an invite or a consent value as a
      short versioned token that carries a key id, a purpose and an
      expiry, read back against a list of keys; a token spent once through
      the caller's store, for which the component hands out the id and the
      compare-and-set and does no I/O; and a token its owner keeps only as
      `sha256:` and the hex of its digest, compared in constant time. The
      owner's choices: its own format, signed with HMAC-SHA-256 by default
      and Ed25519 as an option through `crypto`'s ports; tokens stored only
      as `sha256:` hashes; and `crypto::jws` stays for interop. The hard
      part: rotation by key id, clock skew at the expiry, a spend-once that
      is one compare-and-set and not a read and then a write, which lets
      two claims race, and the token itself a `Secret` that never prints.
      Confirmed (2026-12-09): the form is plain URL-safe text parts
      (key id, purpose, issued, expires, nonce, subject, signature), the
      key deciding the algorithm, behind a versioned prefix a secret
      scanner can spot, which `redact` recognises in every language.
- [ ] **P9.5 `mail` through HTTP APIs.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A `vendors` module of `mail` (L2), as
      `oauth` has one, with a TS twin, since a Worker sends through an API
      and not through SMTP; for Reef's R5.2: a message written once and
      handed to Postmark, Resend, Mailgun or Microsoft Graph as a request
      value, and to SES as raw MIME, with each answer read as sent,
      refused, or to be tried again. The owner's choices: three projects
      ask for it, so it is taken, and SES takes the raw message. The hard
      part: SES's signature is `aws`'s, in the same layer, so the caller
      signs that request; Graph takes an OAuth token the caller passes in;
      each vendor caps recipients and size in its own way; and an API key
      is a secret.
- [ ] **P9.6 What a language is called and how it is written.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) For Reef's
      R5.3, in `locale` (L1) and `messageformat` (L2), each with its PHP
      and TS twins: a language's names from CLDR, its writing direction,
      whether a code is ISO 639-1, and the code a name is of; and sample
      numbers for each plural category of a language, from CLDR's
      `@integer` and `@decimal` samples, for an editor that shows one
      field per category. The owner's choice: which names are carried is
      not fixed in advance; the box's agent proposes the data set, with
      its size against the packages' budgets, and the owner confirms it
      before it is built. Confirmed (2026-12-09): each of the 668 keys
      CLDR names in English (`en-GB`, `pt-BR`, `zh-Hant` among them) with
      its English name and its own name, written as CLDR writes them; a
      name is matched without case or accents through a folding table
      the generator writes; direction lives in `locale` alone, and
      `messageformat` asks it; plural samples are CLDR's entries as first
      and last values, at most 8 per category and kind, with a flag when
      CLDR's list goes on; no twin asks the platform for a name. The hard part: the size of the data in the module and in
      the PHP package, since names in every language are large; the
      direction comes from the script, which the likely subtags give; and
      the deprecated two-letter codes (`iw`, `in`, `ji`, `jw`, `mo`) are
      not ISO 639-1 codes.
- [ ] **P9.7 VAPID and `webpush`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) VAPID (RFC 8292) in `crypto` (L1): the
      token signed with ES256 through `Signer`, its `aud` the endpoint's
      origin, an expiry within 24 hours and a `sub` that is a `mailto:` or
      an `https:` address, and the `vapid t=…, k=…` value. A new L2
      `webpush`, with PHP and TS twins, builds the whole send request (the
      body sealed by `PushSealer`, the VAPID header, `TTL`, `Urgency` and
      `Topic`) and reads the push service's answer as gone (404, 410), too
      large (413) or rate-limited (429). The owner's choice: the send
      request is a component, so that no caller builds half of it. The
      hard part: an ECDSA signature is random, so the vectors verify one
      rather than compare its bytes; Apple refuses a `sub` of any other
      form; and the private key never prints.
      Confirmed (2026-12-09): which push hosts to trust is the caller's,
      through `Endpoint::host`; any 2xx answer is created; TypeScript's
      `HttpRequest` body takes bytes, so a push request is an
      `HttpRequest` in every language.
- [ ] **P9.8 `crawl`: robots.txt and sitemaps.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L2
      component with PHP and TS twins: robots.txt (RFC 9309) read within
      bounds, whether an agent may fetch a path, its crawl delay, and the
      answer's status read as the RFC says (a 4xx allows everything, a
      5xx nothing); sitemaps and sitemap indexes read through `xml` and
      written. The hard part: the copies disagree on which group applies
      (the RFC's one named group, or Google's merge of them) and on `$`
      and wildcards, and a hostile file is matched within a bound of work.
- [ ] **P9.9 `jsonld`: JSON-LD in HTML.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A new L2 component with PHP and TS
      twins: JSON-LD script blocks found through `xml`'s HTML reader
      within bounds, a broken one skipped, `@graph` and arrays flattened,
      `@type` matched whether it is a string, an array or a full IRI,
      nodes walked to a depth cap, and ISO 8601 durations read and
      written; and a writer that escapes `<`, so that the data cannot
      close its element. A typed record, such as a recipe or a product,
      stays with the caller. The hard part: the copies cap the depth
      differently or not at all, and one compares `@type` to a string and
      misses every array.
- [ ] **P9.10 `ident`: standard identifiers.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new L1
      component with PHP and TS twins: GTIN with GS1's restricted
      prefixes, IBAN by mod 97, EU VAT numbers by each country's check,
      KvK numbers, Dutch postcodes and E.164 phone numbers (with the
      `(0)` trunk digit), each checked and written in its normal form.
      The hard part: Greece is `EL` in a VAT number and `GR` in ISO 3166,
      a Dutch VAT number has two checksums, and a phone number is read
      without per-country metadata tables.
- [ ] **P9.11 A circuit breaker.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) `backoff` (L0) gains `Breaker`, with its
      PHP and TS twins: a plain value a store can hold, which admits a
      request at a time and settles with its outcome, pauses for a
      `Backoff`'s waits, counts a failing target once and opens at once
      on a 429; `pace` (L3) wraps any `Http` in one. The hard part: which
      answers count as failures, and a breaker shared across isolates
      lives in the caller's store.
      Confirmed (2026-12-09): a 5xx other than `501`, `408`, a timeout and
      no connection are failures; every other answer closes the breaker,
      a late success included; a `429`, a `403` that `http` reads as a
      rate limit and a body a `Hint` reads as one open it at once, for the
      wait named held to the pause's longest. A trial holds the half-open
      breaker for a lease that runs out where it never settles; a late
      failure while open is passed over, and a late `429` extends the
      pause; a failing trial on the last counted target hands the trial
      on. The target is kept as its 32-bit FNV-1a hash. `Trip::STANDARD`
      opens after 5 failures, pauses 30 s doubling to 30 min, jittered,
      with a trial lease of a minute. In `pace` a store that cannot be
      read or written refuses every request, as a refusal of its own.
- [ ] **P9.12 `units`: byte sizes.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, S) A new L0 component with PHP and TS twins:
      sizes read and written in decimal (`GB`) and binary (`GiB`) units,
      each by its own name. The hard part: a copy that divides by 1024
      and still writes `GB` shows 1.5 GB as 1.4 GB, and the rounding is
      the same in every language. The owner's choices: a size is at most
      2⁶³ − 1 bytes in every language, the most PHP's integer holds;
      a size read is rounded to the nearest byte, a half up, as a size
      written is; and `units` may name `named`, in its own layer (SPEC
      2.2's sixth edge), so `Unit` is a `named!` set.
- [ ] **P9.13 `csv`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, S) A new L1 component with PHP and TS twins,
      in L1 so that it reads its bytes through `lines`: `statement`'s CSV
      reader made public (the delimiter found, a byte order mark, caps),
      which `statement` then reads through, and a writer that guards a
      cell a spreadsheet would run as a formula. The owner's choice: a
      cell whose formula sign comes after leading spaces, tabs or line
      ends is guarded too, since a spreadsheet skips them before it reads
      a formula, as OWASP advises; a cell that is wholly a plain decimal
      number (an optional sign, digits, and optionally a `.` and digits,
      no exponent, no space) is not guarded, so `-5` and `+5.5` stay
      numbers and `-5e3`, `- 5` and `-5+1` are guarded; the full-width
      signs `＝`, `＋`, `－` and `＠` are guarded too; `statement` reads
      UTF-16 by its byte order mark in every line-based format, through
      `csv`; and neither Excel's `sep=` line nor the refusal of a zipped
      spreadsheet is read. The hard part: every sign a
      spreadsheet starts a formula with, and a guard that a reader of the
      file can take off again.
- [ ] **P9.14 A digest of parts, and buckets.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S) In `crypto`
      (L1), with its PHP and TS twins: one SHA-256 of a named domain tag
      and a list of parts, each framed so that no two lists give the same
      bytes, written as hex, whole or half; `doctor`'s fingerprint, which
      Lunarlight writes three times, in Rust, PHP and TS, is taken from it
      in place of its own. Beside it, a stable bucket for a subject in an
      experiment, and a percentage rollout, with no modulo bias. The hard
      part: a stored fingerprint cannot change, so each framing in use
      (netstrings, as `doctor` writes them, and a length as a `u64` in
      either byte order) is a named option, and `doctor`'s answers stay
      as they are.
- [ ] **P9.15 `registry`: package-registry readers.** (agent:
      `lunarlight-extractor`, L) A new L2 component, Rust only, on `http`
      and `version`: requests for npm, crates.io, Packagist (`composer/2.0`,
      minified), PyPI's simple API (PEP 503 and 691) and Docker Hub, and
      each answer read within bounds into the newest versions; an OCI
      registry's `_catalog`, with its paging, goes into `oci`. The owner's
      choice: two projects ask for it, so it is taken. The hard part:
      Packagist's `~dev` and `__unset` expansion, crates.io's required
      `User-Agent`, Docker Hub's token exchange, and answers of several
      MiB.
- [ ] **P9.16 `chat`: chat-post payloads.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A new
      component with a PHP twin, at L3, as `activitypub` is, because it
      builds on `markdown`'s chat profiles: the payload of a post to
      Slack (blocks), Discord and Teams within each vendor's limits, such
      as Slack's 150 characters for a title, 3000 for a section and 50
      blocks, and Discord's 2000 characters with mentions of nobody. The
      owner's choice: a second project, in another language, asks for it,
      so it is taken. Confirmed (2026-12-10): Matrix and Mastodon beside
      Slack, Discord and Teams, as a consumer already posts to all five;
      its PHP side comes through the extension (P4.0), with no pure-PHP
      package. The hard part: the vendors change their limits, a limit
      counts characters or UTF-16 units, and an incoming-webhook URL is a
      credential.
- [ ] **P9.17 `lines`: text from bytes.** (agent: `lunarlight-extractor`,
      S) Rust only: bytes read as text with a byte order mark, as UTF-16
      in either byte order, or as Windows-1252 for old exports, which
      `xml` and `statement` then read through. The hard part: a lone
      surrogate is refused, not replaced, and a length bound counts the
      bytes before they are decoded.
- [ ] **P9.18 `named`: did you mean.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, S) For a misspelt name, the nearest
      known one within an edit budget, or none, with PHP and TS packages
      for `named`, which a PHP project asks for. The hard part: the budget, counted in characters, not
      bytes; which of two equally near names wins; and case. The owner's
      choice: every refusal of an unknown name of a `named!` set, and of
      `lunarlight-check`, says the nearest known name within the
      standard budget, in all three languages, with its messages and
      vectors.
- [ ] **P9.19 `forge`: webhook events in one model.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) Which forge
      and which event a delivery is, from its headers, and its push,
      release, pull-request and workflow-run payloads read into one model
      (the ref, before and after, the changed paths), in `forge` and its
      PHP and TS packages; verifying a delivery stays with `webhook`. The
      hard part: GitLab's "Push Hook" beside its "Tag Push Hook", Gitea's
      and Forgejo's headers both sent, and a commit list cut short (GitHub
      sends 20).
- [ ] **P9.20 `ci`: the run's ID token, the cache and artifact services,
      and workflow files.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) In `ci` (L2): a request for the CI run's
      own OIDC ID token from what its environment holds (GitHub, GitLab's
      `id_tokens`, CircleCI, Azure), which a caller hands to `oauth`'s
      federated assertion, with PHP and TS twins; requests to GitHub
      Actions' cache and artifact services and the upload to the signed
      address they give, Rust only; and a workflow file read through
      `yaml`: its triggers, its jobs, each step's `uses:` with its
      reference grammar and whether it is pinned to a full commit sha,
      and its `permissions:`, with a PHP twin. The hard part: the cache and artifact
      services are undocumented and GitHub changes them, a token and a
      signed address are credentials, and a workflow file holds anchors
      and expressions that are read within bounds.
- [ ] **P9.21 `ical`: iCalendar events.** (agent: `lunarlight-extractor`,
      then `lunarlight-bindings`, M) A new L2 component with PHP and TS
      twins, at L2 because it builds on `schedule`'s calendar arithmetic:
      `.ics` events read within bounds and written, with `RRULE`
      recurrence expanded in a zone across daylight saving, UTC, `TZID`
      and all-day times, alarms and free or busy time. The hard part:
      lines folded at 75 octets of UTF-8, never inside a character; text
      escaped so that a value cannot start a property of its own; and a
      recurrence that is expanded within a bound of work.
      Confirmed (2026-12-10): `schedule`'s zone conversion takes a gap
      choice (the jump, or RFC 5545's shift by the gap's length) and its
      zone and calendar helpers are public in every language, so `ical`
      uses them; a `TZID` is the file's own `VTIMEZONE` where it defines
      the name, otherwise an IANA zone from the caller's lookup, and an
      unknown name is refused; the writer writes a `VTIMEZONE` from the
      zone database for the years its events span; all of RFC 5545's
      RRULE is expanded within a window, at most 10,000 occurrences and
      one 400-year cycle of dates examined, cut short rather than failing;
      a time that cannot be read refuses the file.
- [ ] **P9.22 `webauthn`: passkeys on the server.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, L) A new L2
      component with PHP and TS twins, sans-IO on `crypto`'s ports: a
      registration and an assertion checked (the client data, the
      authenticator data, the public key in its COSE form, the sign
      counter and the challenge's lifetime), with every attestation
      format: `none`, `packed` (self and with a chain), `tpm`,
      `android-key`, `android-safetynet` while it is still issued,
      `apple` and `fido-u2f`, each X.509 chain checked to roots the
      caller gives. The owner's choices: what is accepted is the caller's
      to configure, with safe defaults, which the box's agent proposes
      for the owner to confirm (such as `none` accepted, user
      verification required, and a format the caller did not allow
      refused); and every format is held by vectors, the specification's
      own and samples from real authenticators among them. The hard part:
      it is security-heavy, since every check is one an attacker probes;
      CBOR and COSE are read within bounds; and the X.509 chains, with
      each format's own rules on its certificates, are the heaviest part
      of it.
      Confirmed (2026-12-10): the design's defaults (only `none` and
      `packed` self-attestation until the caller allows a format and gives
      its roots; user verification required; exact origins; a
      non-increasing counter and a chain that reaches no root refused,
      each with an opt-in; synced passkeys allowed); `android-safetynet`
      is not built and is refused as unsupported; ML-DSA is built with
      the rest, ES512 and Ed448 are not; L0 `cbor` is a component of its
      own and X.509 lives in `crypto`; all six phases, in order.
- [ ] **P9.23 `ip`: address ranges, and special-use names.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S) A new L0
      component, `ip`, with PHP and TS twins and vectors every language
      answers: a CIDR range read and matched, and an address in its
      canonical form, with the host bits masked and an IPv6 address keyed
      by its `/64`, for rate limits and allow lists. It is at L0 because
      it needs no other component, only the addresses `core::net` has, so
      its error is a kind with no `problem` feature. `http`'s host checks
      and `egress`'s refusals use it in place of their own. Special-use
      host names stay in `http::HostName` (L1), which answers whether a
      name is one, by IANA's registry and `internal`, with `lan` and
      `localdomain` as a named extra set, in `http`'s PHP and TS packages
      too; `egress` refuses a special-use name by default. The owner's
      choice: ranges and canonical addresses are a component of their
      own, which `http` and `egress` use. The hard part: an IPv4 address
      written inside an IPv6 one, and IANA's registry, which grows.
      As built (2026-12-09): a range with host bits set is refused
      (`around` masks on purpose), a zone id is refused, an IPv4-mapped
      address matches as IPv4, and `egress` also refuses `lan` and
      `localdomain` by default. `http` takes no dependency on `ip`: its
      jar's and `Base`'s host tests are looser on purpose, so only
      `egress` reads addresses through it.
- [ ] **P9.24 `redact`: more token shapes.** (agent:
      `lunarlight-extractor`, S) The shapes of Anthropic, OpenAI, Linear,
      npm, Shopify, SendGrid and Cloudflare keys, and an IBAN or a Dutch
      BSN as a shape whose checksum holds (mod 97, the 11-test), in the
      crate's tables, which the PHP and TS twins read. The hard part: each
      shape passes the must-not-match corpus, and a checksum keeps a
      number in prose from being taken for an IBAN or a BSN.
- [ ] **P9.25 `webhook`: a third wave of vendors.** (agent:
      `lunarlight-webhook`, S each) Plug&Pay, Booking Experts,
      WebinarGeek, Resos and ActiveCampaign, and a scheme that writes its
      signature as `sha256=` and a hex digest, each from the vendor's own
      documentation, with vectors, in every language, and each in
      `.docs/webhook-vendors.md`. The hard part: what each vendor signs
      (the body as sent, or with a timestamp) and how it writes the
      signature.
- [ ] **P9.26 `oci`: referrers.** (agent: `lunarlight-extractor`, S) The
      referrers API as request values and its answer read, with the
      `sha256-<hex>.sig` tag a registry without that API keeps a cosign
      signature under, read as the same thing. Values only; checking the
      signature stays with the caller. The hard part: a registry that
      answers the referrers API with a 404, and an index that is paged.
- [ ] **P9.27 `config`: where an error is.** (agent:
      `lunarlight-extractor`, S) A config error names the line, the column
      and the key path it is at, in every format `config` reads, in the
      crate and its TS twin, with vectors; two consumers carry the same
      thing of their own today.
- [ ] **P9.28 Connection ports.** (agent: `lunarlight-extractor`, M) A
      port for a TCP stream that is upgraded to TLS and one for a
      WebSocket, beside `http`'s, so `mail`'s SMTP session and `gateway`'s
      sessions run over a caller's connection, with a native adapter and a
      fake in `testkit`. Confirmed (2026-12-10), from the design in
      `.planning/internal/scratch/p9.28/DESIGN.md`: the ports are a new L1
      crate of their own with their own adapter crate, and the TLS setup
      `egress-reqwest` and `store-postgres` each write becomes one shared
      piece; `port!` gains a form for a connection (`Send`, `&mut self`),
      with ADR-0002 changed in place; `egress` checks every connection as
      it checks a request (its hosts, then the addresses a name resolves
      to, the connection held to them) and refuses to write a secret
      before TLS unless the dial allows cleartext; a policy that names a
      proxy tunnels connections through it with HTTP CONNECT; read waits
      are the drivers', by the caller's clock, and `mail`'s are RFC 5321's
      per stage; a TLS client certificate on the policy; a full WebSocket
      (text, binary, pings, close with a code); the drivers Rust only; the
      first `egress` vectors; and the Workers adapter as the last batch.
- [ ] **P9.29 `forge`: a GitHub App's installation token.** (agent:
      `lunarlight-extractor`, S) The app's JWT signed through `crypto`, the
      installation looked up, and its token asked for and read, sans-IO,
      the token a `Secret`, in the crate and its TS twin, with vectors.
- [ ] **P9.30 `rand` without the system generator by default.**
      (agent: `lunarlight-extractor`, S) The system generator behind a
      feature of its own, so a crate that takes `Random` as a port pulls in
      no `getrandom`; every caller that wants it names the feature. A
      consumer's architecture rule keeps runtime code out of its core,
      which `getrandom` counts as.

Not now, each with what would change that:

- **Invoices, OData and uploads.** Domain pieces more than plumbing; each
  is taken when the owner asks for it.

---

## Release 0.1.0 (agent: `lunarlight-architect`)

- [ ] All P0–P4 boxes ticked except P2.6, vectors green in five implementations, fuzzers
      run 1h each without a finding.
- [ ] Flip `publish = true`, publish crates, Packagist and npm, tag `v0.1.0`,
      and announce it. The release copies `LICENSE.md` into each crate,
      Composer and npm package before it is packaged, and a release check
      fails a package that lacks it.
