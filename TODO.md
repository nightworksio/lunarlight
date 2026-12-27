# Lunarlight — TODO

The one working list. Each work package names the agent that owns it (defined
in `.claude/agents/`), what it reads first, what it must deliver, and when it
counts as done. Read `SPEC.md` and `AGENTS.md` before any package.

Order: **P0 runs first and alone.** After that, packages in the same phase can
run in parallel, each on its own files in the one checkout. Work lands as
signed, atomic commits on `main`, each of which builds, and is checked in
batches before a push. A package's box is ticked once its batch passes.

Quality comes first (the owner, 2026-12-13). An open Q box, a review finding
and a failing check are worked before any feature box starts, and a feature
box waits while one is open that its files touch.

After them, the feature boxes are taken by who can adopt them:

- what a project that adopts from git today asks for first, smaller before
  larger;
- the release's own work (P4.0 and P4.6) beside them;
- what a project waiting for the release asks for beside that, so it is
  built by then.

A box no project asks for is ranked among them by its size and worth.
Later, after all of these: the languages of P6.5 to P6.11.

Moth (P10) is ranked with the feature boxes by who can adopt it, and the
boxes of the kit it builds on, P9.74, P9.93, P9.94, P9.96 and P9.97, are
taken before it.

Where a package's code is lifted from is an internal note, not part of this
repository (AGENTS.md).

---

## Handoff — 2026-12-21

The sweeps by hand on `7266ef51a` found single mutants, each killed by a
commit of its own on main. Start `ci.yml`, `fuzz.yml` and `whole.yml` day
0 to 6 again on the last sha. Green means all of them green on that one
sha.

Pre-push checks: review the batch and fix every finding, then
`just ci`, vectors-touched and `commits.sh` against origin/main, gitleaks
over the range, the PHP width check where PHP changed, and no CI run in
progress. Build only in Lunarlight's own targets, and nothing below
12 GiB free.

Sonar: our check fails on any open issue and where SonarCloud's quality
gate fails, on a pull request and on main. A finding that is right as
written is marked Accepted in SonarCloud by the owner, with its reason;
the repository holds no list of them. CodeQL alerts 114–118 are false positives (owner,
2026-12-19).

Consumer owes waiting (P8 ranks them):

- Owes 47–54 are built. Once the sweeps are green on one sha, send the
  consumer that sha with the API names:
  - 47: `NodeInfo::to_json_sorted_with`, TS `toJsonSorted`.
  - 48: `lunarlight_idna::host::is_host_name`, re-exported by mail; it
    refuses a bare dotted IPv4.
  - 49: Resend `Api::message_id_request` and `Api::read_message_id`.
  - 50: `Target::cut_with` with `Kind::BadProfile`, and
    `Profile::held_to`; `[x]` and `[ ]` as task marks are refused.
  - 51: `Update::semver_step()`, TS `semverStep`.
  - 52: the field `Bumps::left_out` and `Bumps::complete()`, TS `leftOut` and
    `bumpsComplete`.
  - 53: `Bumps::read` reads a subject of one package (`Bump x`), and
    `Bumps::declared` counts a group's line of the body.
  - 54: a Slack section is sent `verbatim`, and `Vendor::Slack.profile()`
    breaks no sigil.
- Owes 69–71 and 73–75 (Matrix) are built; 72 is the cut's own cap on
  mentions, owe 58:
  - 69: `Target::read_pins` refuses a list that is not read whole, and
    reads none only for `404` with `M_NOT_FOUND`.
  - 70: `Target::read_history` names a Matrix room's next page for as
    long as the homeserver names an end.
  - 71: `Target::delete_keyed`.
  - 73: `Target::note_written` takes a `Written`, a text with its HTML
    beside it, for a Matrix room as for a Discord bot.
  - 74: `Target::answer_written` and `answer_written_with`,
    `Reply::kept`; `Target::sync_joined`, `Inbox::read_joined`,
    `Inbox::matrix_local`, `Inbox::owned_by`, `MOST_JOINED_BYTES`;
    `Target::pressed_answer`, `Inbox::read_press`.
  - 75: `PAGE_EVENTS`, the 15 events a page of a Matrix room asks for.

The owner's setup for the release train is under Release 0.1.0 below.
It needs the rulesets, a GitHub App with `TRAIN_APP_ID` and
`TRAIN_APP_KEY`, and a dry run before 0.1.0.

---

## P0 — Skeleton (agent: `lunarlight-architect`)

- [x] **P0.1 Workspace.** The workspace manifest, the tool configurations and the `justfile`.
- [x] **P0.2 Licence.** `LICENSE-APACHE`, `LICENSE-MIT`, `NOTICE.md`, `ETHICS.md`, `SECURITY.md`, `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md`.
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
- [x] **P1.6 `xml`** (agent: `lunarlight-extractor`, S). Fuzz targets of
      its own for `parse` and `Reader`. The reader with the bytes of every
      part, the escape helpers and the `problem` conversion are in the
      tree, and `statement` reads CAMT through it.
- [x] **P1.7 `lines`** (agent: `lunarlight-extractor`). One line index for
      every crate that says where a byte is: lines and columns in bytes,
      characters and UTF-16, and the way back, as SPEC §2.2 L0 says. Vectors.
      Then `facts`, `statement`, `markdown` and `doctor` take their lines
      from it.
- [x] **P1.8 `json`** (agent: `lunarlight-extractor`). JSON read with the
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
- [x] **P2.7 `markdown`** (agent: `lunarlight-extractor`). CommonMark, GFM
      and MDX read into a tree with byte offsets, as SPEC §2.2 L2 says, never
      stopping the process: each document the parser panics on is refused
      first. Front matter in YAML and TOML read and written back byte for
      byte. Limits, vectors, and a fuzz target over every option.

Not now, with what would change that:

- **`statement`: ABN AMRO and Rabobank.** How each writes tag 86 of an MT940
  file, taken from the bank's own format description, with vectors. Worth
  doing once those descriptions are in hand and a project reads those
  banks' files.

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
- [x] **P3.11 `store`: a glue crate per dialect** (agent: `lunarlight-extractor`). `store-sqlite-dialect` and `store-postgres-dialect` hold what the backends over one database share, placed as `store-js` is, and `store` keeps nothing of one database.

---

## P4 — Bindings (agent: `lunarlight-bindings`)

- [ ] **P4.0 PHP is the extension alone.** (agent: `lunarlight-bindings`
      and `lunarlight-architect`, XL; its setup and its native components
      beside the P9 boxes) The owner's
      decision (2026-12-10): shared hosting and other hosts an application
      cannot add an extension to are out of scope, so the pure-PHP
      packages under `packages/php/` are retired and PHP applications use
      `ext-lunarlight`. Confirmed choices: the extension registers every
      `Lunarlight\…` class natively in Rust, so `use` lines do not change;
      a plain value stays a read-only property, served by a getter, and
      only what holds a credential is a method; only what two carriers carry
      goes through `bindings/bridge`, the rest is wrapped over its crate;
      enums with methods get them through ext-php-rs, time-boxed, else a
      companion class; no pure-PHP fallback for anything, `Secret`
      included; one Composer package, `nightworksio/lunarlight`, with the
      stubs and the framework adapters, requiring `ext-lunarlight` at the
      same version; thread-safe Linux builds beside the others, Windows
      unbuilt; NativePHP desktop is unsupported on every system; NativePHP
      mobile reaches Rust through a plugin (P4.6). Its setup (B1 to B5)
      runs beside the P9 boxes: the packages stop handing work to the
      extension, the extension carries their enums, exceptions and `Seen`,
      and then all the packages are deleted at once, not each as its
      component goes native; `Learned` (P8.5) is declared once `Secret`
      and `Clock` are native, and `Difference` with `Alike`, so each API
      is built once in its final shape; the extension's suite runs as a
      cargo test, and its runners write a `HeaderError`'s places through
      one helper, as the TS runners share `headerPlaces`,
      and its coverage and mutants hold it as every engine's do, blocking
      promotion from the first run. Its native components (B6 on) run beside the P9
      boxes: a component built earlier gets its native class in its own
      batch, and a new component's class lands with it. No pure-PHP code is
      written; a part lands in Rust, its vectors, its TypeScript twin and,
      once its component has one, its native class, and a PHP package
      whose crate gains a vector kind it does not answer passes over that
      kind; and the PHP packages' mutation and coverage gates do not block
      promotion, so a PHP package need only pass its tests, its
      vectors and the packages' rule tests. The plan, with its order of
      work, is
      `.planning/internal/scratch/orch/p4.0-plan.md`.
- [ ] **P4.6 A NativePHP plugin for phones.** (agent:
      `lunarlight-bindings`, L, after P4.0) Swift and Kotlin bridge
      functions over a C ABI to the Rust engines, built for iOS and
      Android, with the same `Lunarlight\…` classes in PHP and its own
      vectors runners. It carries `redact`, with a handler that redacts a
      batch of log lines in one call, and `secret` as a handle first.
      Its first spikes: the cost of one call on a device, and how a plugin
      links a prebuilt framework into NativePHP's generated project.

- [x] **P4.1 PHP polyfills** for redact, webhook, statement, cassette, doctor,
      problem, locale, messageformat under `packages/php/`, passing the vectors. The redact package
      ships a Monolog processor.
      The webhook package ships a PSR-15 middleware. Retired by P4.0: PHP
      is the extension alone, and the packages are deleted.
- [x] **P4.2 `ext-lunarlight`** (agent: `lunarlight-bindings`, S). CI
      builds it on macOS as it does on Linux, on PHP 8.4 and 8.5, and runs
      the vectors through it there. The extension itself is in the tree:
      ext-php-rs, a feature per component, `// SAFETY:` on every unsafe
      block, PIE metadata, and the Linux builds with their vectors. The
      delegation from the polyfills and a benchmark against them retire
      with the polyfills (P4.0).
- [x] **P4.3 Check the NativePHP constraint.** Find out whether NativePHP
      desktop and mobile can load `ext-lunarlight`. Write the answer and its
      evidence in `.docs/nativephp.md`. If mobile cannot, mobile uses the polyfill only, and that is fine.
- [x] **P4.4 TS packages + wasm** for webhook, redact, cassette, doctor,
      problem, locale, messageformat under `packages/ts/` and `bindings/wasm`. WebCrypto in the pure-TS
      webhook package. Size budget enforced in CI. A test that runs the packages
      inside `workerd` (Miniflare), because Workers are a target.
- [x] **P4.5 The PHP packages for `messageformat` and `statement`.**
      Each passes its vectors, and hands its work to the extension through
      `nightworksio/lunarlight-bytes`'s version check. Both are in
      `packages/php/`. Retired by P4.0, as P4.1 is.

---

## P5 — Adoption spikes (agent: `lunarlight-adopter`; draft PRs in the target repositories)

- [ ] **P5.1**: one component adopted in a project that builds on
      Lunarlight, whose existing tests pass unchanged. Which, and what it
      replaces, is in the internal note.

---

## P6 — More languages (agent: per item)

Starts when P4.1, P4.2 and P4.4 are ticked; the release waits only for P6.3.

The owner's choice: the languages come at the very end, after every other
package; the bridge (P6.1) is in the tree. The C ABI (P6.3) is the
exception: the release waits for P4.6, which stands on it, so it runs
beside P4.0. Python (P6.2) is ranked with the feature boxes, for an SDK
that needs it; P6.4 onwards waits.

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

Every slice delivers, for the components it names: the shim, the language's
package with the API of the extension's classes and the TS packages, a
runner that reads every file of `vectors/<component>/`, a secrets test that prints every type
holding a credential with every printer the language has, and the release
job for its registry.

A language's first slice carries `redact`, `webhook` (`verify`,
`verifyToken`, and `once` through the question loop), `statement`,
`messageformat` and `locale`. `doctor`, `cassette`, `problem` and
`egress`'s address check come in one later slice that serves every
language at once.

- [x] **P6.1 `bridge`** (agent: `lunarlight-bindings`). `bindings/bridge`,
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
      maturin and published with PyPI trusted publishing. Size: M. Left: the
      first upload, which `release.yml`'s `pypi` job makes from 0.1.0.
- [x] **P6.3 C ABI** (agent: `lunarlight-bindings`). `bindings/c`,
      `lunarlight-c`: handles, owned buffers, error kinds and tasks over the
      bridge, with a committed `lunarlight.h` that CI regenerates and
      compares. Built as a native library and for `wasm32-unknown-unknown`
      with no imports. `// SAFETY:` on every block, and Miri over its tests.
      Size: M.
- [x] **P6.4 Go** (agent: `lunarlight-languages`). `packages/go/<component>`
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
      over the core-wasm build compiled to JVM bytecode when the jar is
      built. The components Go has are there, with `hls`, `http`'s byte
      ranges and `schedule`. Left: publishing to Maven Central, which asks
      for a proven namespace and a signing key. A Panama FFM carrier for
      Java 22 and later is a second box, taken only if a benchmark asks for
      it. Size: L.
- [ ] **P6.7a Android 8** (agent: `lunarlight-languages`). The packages on
      API 26 and 27. Endive 1.3.1 does not start there: the static
      initialiser of its `OpcodeImpl` looks up `java.lang.invoke.VarHandle`
      and catches `NoSuchMethodError` alone, where a runtime without the
      class throws `NoClassDefFoundError`. The mend is a line there: catch
      `LinkageError`, which is above both, so it falls back to the fence of
      `sun.misc.Unsafe` it has already. The memory it runs
      on unless another is asked for needs no such class. Then `api` in
      `.github/scripts/android.sh` and the README follow. Size: S.
- [ ] **P6.8 Elixir** (agent: `lunarlight-languages`). `bindings/elixir`
      (Rustler) and `packages/elixir/<component>`, with NIFs published with
      rustler_precompiled and `statement` on a dirty CPU scheduler. Size: M.
- [ ] **P6.9 Swift** (agent: `lunarlight-languages`). `lunarlight-c` as an
      XCFramework (iOS, iOS simulator, macOS) and `packages/swift`, published
      through a Package.swift where SwiftPM can read it. Size: M. Left: the
      release. SwiftPM reads a tag and a `Package.swift` at the top of a
      repository, and this one's top is not a Swift package.
  - [ ] Owner: where it is published from. Recommended: a repository of its
        own, `lunarlight-swift`, as Go's module has, which a release writes
        what `swift.sh package` makes to, tags `<version>` and attaches the
        zip of the engine to, with a deploy key of an environment. A
        `Package.swift` at this repository's top would have every
        application clone the whole of it.
  - [ ] Then: the two jobs of `release.yml`, on a Mac and pushing from
        0.1.0, with `swift` among the train's registries.
  - [ ] Owner: Linux from a release. SwiftPM 6.2 takes a static library for
        Linux in an artifact bundle, and the package builds with 6.0.
        Recommended: iOS and macOS alone until a server asks for it.
- [ ] **P6.10 The proof components through the bridge** (agent:
      `lunarlight-bindings`). `doctor` (report and its renderers), `cassette`
      (reader, replay matching, and the recorder's leak gate, with the host's
      HTTP as a question), `problem`, and `egress`'s address check, in the
      bridge and so in every language at once. Size: M. In the tree: the
      bridge, the C ABI, Go, Python and the JVM.
- [x] **P6.11 WIT component** (agent: `lunarlight-bindings`).
      `bindings/wit`: the bridge's surface as a WIT world, built for
      `wasm32-wasip2`, with its vectors run under wasmtime, for Spin and
      wasmCloud applications in any language. Size: M.

Not now, each with what would change that:

- **napi-rs for Node.** The TS packages already run the wasm build in Node.
  It is worth doing only if a benchmark of `redact` on a Node server shows
  the module is the bottleneck. Then it is a `useNative()` beside `useWasm()`.
- **Dart/Flutter.** Size L and low demand. Worth doing when an application
  asks.
- **UniFFI as the shared layer.** Its licence (MPL-2.0) is one `deny.toml`
  refuses, its async foreign traits need `async-trait`, and the records it
  generates print their fields.

---

## P7 — More components (agent: per item)

- [x] **P7.1 `signature`: the older schemes.** (agent: `lunarlight-extractor`,
      M) The Cavage draft as a module of its own (its `Signature` header read
      within bounds; the signing string from `(request-target)`, `(created)`,
      `(expires)` and the named headers; the legacy `Digest` header; the
      `Date` or `created` window with a caller's skew; `hs2019` leaving the
      algorithm to the key), and Data Integrity `eddsa-jcs-2022` proofs over
      json's canonical form, held by the W3C vectors. Sign-and-verify vectors
      with JWK keys, and a fuzz target for the `Signature-Input` reader.
- [x] **P7.2 `markdown`: vectors and fuzz targets for `chat` and `html`.**
      (agent: `lunarlight-extractor`, M) Case kinds for a profile and its
      Markdown, for chunks and for `html`'s three forms; fuzz targets
      `markdown_chat`, `markdown_chunk` and `markdown_html`.
- [x] **P7.3 Typed records and a seal over the store.** (agent:
      `lunarlight-extractor`, M) Compare-and-set records with a type of their
      own over `Kv`, and values sealed through `lunarlight-crypto`'s `Sealer`
      in its one sealed form.
- [x] **P7.4 `store-spin`.** (agent: `lunarlight-extractor`, M) A `Kv`
      adapter over Spin's key-value store, run in Spin in CI.
- [x] **P7.5 `yaml`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, L) A bounded YAML reader at L1, with vectors,
      the extension's classes and a TS package.
- [x] **P7.6 arch: what each layer may use from outside.** (agent:
      `lunarlight-architect`, M) A per-layer allow-list of outside crates and
      a list of the runtime crates no core crate may reach, checked over every
      workspace (Q1.1).
- [x] **P7.7 `toml`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, L) A TOML file read and edited in place at L1,
      with the one writer of a TOML string, the spelling of a value
      written without quotes, vectors and a TS package. `config` hands its
      `Toml` on under its own name, and `markdown` reads and writes TOML
      front matter through it.

---

## Q — Quality and architecture (agent: per item)

What a review of the committed code asks to change, from the architecture
down to names. The items are each in a file of their own part, by number,
so `grep -rn 'Q4.6' TODO.md .docs/todo` finds any box:

- [Q0 to Q10 and Q12 to Q14](.docs/todo/quality.md): what the owner chose, then
  architecture, API, duplication, the five rules, cross-language parity,
  tests, performance and safety, dependencies, docs and style, and build
  and CI.
- [Q11, the decided follow-ups](.docs/todo/follow-ups.md).
- [Q14.17 to Q14.30, how `main` stays green](.docs/todo/ci.md).
- [Q15 to Q18, the reviews of 2026-12-11 and 12](.docs/todo/review.md): what a
  hostile input reaches, answers that differ between languages, copies,
  and docs.
- [Q19 and after, the reviews from 2026-12-13](.docs/todo/review-q19.md):
  each pushed batch's review, and what the re-plan found.

---

## P8 — What the projects that build on Lunarlight need next (agent: per item)

Each item has at least two users among the projects that build on
Lunarlight, or one project that writes it in several languages. Several
copies inside one project earn a place too when they build on a component
Lunarlight has: they land as a module of that component, Rust only until
another language asks.

The first two items come before the first push, and P8.1 is taken now,
ahead of every new component, because two projects wait on it; the rest
are taken as agents free up, in the order below, side by side where their
files are disjoint.

- [x] **P8.1 Shared dependencies at the versions the users hold, and the
      licence by its id.** (agent: `lunarlight-architect`, M) `jiff` 1.0,
      `reqwest` 0.13 (in `egress-reqwest`, which lets a user drop its
      `hyper-util` pin), `base64` 0.23 and every other shared dependency
      at its current version, across every workspace, with `cargo deny`
      clean and the sentence in SPEC that holds `jiff` at 0.2 replaced by
      the rule: the shared dependencies follow the versions the users
      hold. Every manifest names the licence as SPDX writes it,
      `MIT OR Apache-2.0`, so a user's `cargo deny` takes a Lunarlight
      crate without a clarification of its own for each. The owner's choice: `oxc` moves to its latest release
      in the same package, with the MSRV raised to the one it needs.
- [x] **P8.2 Vectors an outside implementation can run.** (agent:
      `lunarlight-architect`, M) `vectors/README.md` states the format and a
      small runner contract precisely enough that a project's own code in
      any language can be held to the same answers without depending on a
      Lunarlight package.
- [x] **P8.3 `messageformat`: gettext `Plural-Forms`.** (agent:
      `lunarlight-extractor`, M) Read and evaluate the C expression of a
      `Plural-Forms` header within bounds, and map `msgstr[n]` to CLDR
      categories, with vectors.
- [x] **P8.4 Paths and globs.** (agent: `lunarlight-extractor`, M) A public
      L0 glob component (`*`, `**`, `?`, a path kept below its root), with
      vectors, which webhook's claim patterns use (it is Q11's "one glob
      matcher"); and path templates in `http` (`/x/{id}`: check, match, name
      the parameters, fill with encoding, stays under a base), which
      `cassette`'s matching uses. The owner's choices: character classes and
      escapes are options that are off by default, which P8.13 reads;
      a template's values are taken raw, and a helper that decodes them
      comes with P8.6.
- [x] **P8.5 `redact`: a public leak gate.** (agent: `lunarlight-bindings`,
      S) `ext-lunarlight` carries `Learned`, as the module does. The gate
      with its proof type, the spellings, `Learned` and `Alike` are in
      Rust, PHP and TS, and the extension carries the gate, `Alike` and the
      spellings.
- [x] **P8.6 `http` and `json` values.** (agent: `lunarlight-extractor`, M)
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
- [x] **P8.7 What other copies hold that ours lack.** (agent:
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
- [x] **P8.8 `sse`.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) Server-Sent Events as WHATWG defines them:
      a bounded parser (line ends, `id`, `retry`, the NUL rule), a writer,
      and the reconnect state, with vectors, the extension's classes and
      a TS package.
- [x] **P8.9 `version`.** (agent: `lunarlight-extractor`, M) SemVer,
      Composer and PEP 440 versions read and ordered, image tags, an answer
      for "cannot tell", and the size of a step, with vectors.
- [x] **P8.10 Retrying in TS.** (agent: `lunarlight-bindings`, M)
      `Retry-After`, backoff and one deadline as `pace` and `http` answer
      them, held by `vectors/pace/` (`again/`, `send/`, `outcome/`). The
      `http`, `backoff` and `problem` packages read the waits and say how
      often to try, and `pace`'s `Retrying` takes the clock as Rust's does:
      one made without a clock, by `Retrying.withoutClock`, offers no
      deadline. PHP carries no `pace` (SPEC 2.3).
- [x] **P8.11 `doctor` renderers.** (agent: `lunarlight-extractor`, S)
      Markdown for a CI step summary, SARIF and GitLab Code Quality, in
      Rust, TS and Go and over the C ABI, with vectors. The owner's
      choices: a finding's fingerprint includes what it says, and SARIF
      takes an optional `rooted_at`.
- [x] **P8.12 OAuth 2.0 token grants.** (agent: `lunarlight-extractor`, M)
      Requests as values and answers read: client credentials, refresh,
      JWT-bearer, a federated client assertion and token exchange, a token
      held until shortly before it expires; then the authorization code with
      PKCE and OIDC discovery. Vendor addresses stay with the caller.
      The owner's choice: plain `http` to a host that is not this machine
      only behind an opt-in. The vendors module (the `vendors` feature,
      with the issuer of a tenant named by its id) and the TypeScript
      package are in the tree; PHP has none (SPEC 2.3).
- [x] **P8.13 CODEOWNERS.** (agent: `lunarlight-extractor`, then
      `lunarlight-bindings`, M) The file as GitHub, GitLab and Forgejo read
      it, the owners of a path, and each skipped line with its reason, on
      P8.4's globs, with vectors, in Rust alone (SPEC 2.3). The owner's
      choices: it builds on `lunarlight-glob`; on GitHub a `]` without
      `[` is itself and a `\` skips its line; the default limits are
      3 MiB, 4000 lines and 100 owners on a line; and it has a `problem`
      feature.
- [x] **P8.14 CI environments and webhook sending.** (agent:
      `lunarlight-extractor`, M) Which CI a map of variables describes
      (commit, ref, default branch, pull request, fork); workflow commands
      written safely (annotations, masks, outputs, step summary, a line that
      starts no command); and webhook's sending side: a body signed under a
      scheme, held by the vectors that verify it. The owner's choices:
      Forgejo and Gitea are told by the variables their documentation
      names; `Shown` is a crate of its own; a stamped scheme's label is a
      parameter.
- [x] **P8.15 Editing files other programs own.** (agent:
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
      types among it. `config` and `yaml` have TypeScript packages, and
      of the two the extension carries `yaml` alone, with its edit
      (SPEC 2.3).
- [x] **P8.16 `files`.** (agent: `lunarlight-extractor`, M) Rust only,
      behind a port: a path joined below a directory, nothing followed
      through a link, an atomic owner-only write. The owner's choices:
      `Kept::OWNER` is skipped, not refused, on Windows and WASI; hard
      links are refused by default; `FakeFiles` in testkit holds the
      port's contract.
- [x] **P8.17 `codegen`.** (agent: `lunarlight-extractor`, M) Identifier
      casing, reserved words and string literals per language, and an
      indenting writer with doc comments, with vectors. The owner's
      choices: a generated name is ASCII, any other character parting its
      words; one casing in every language (`HttpServer`); and Python is a
      language it writes for, beside Rust, TypeScript and PHP. The
      extension's classes and the TS package are in the tree.
- [x] **P8.18 OCI Distribution and forge clients.** (agent:
      `lunarlight-extractor`, L) Requests as values: an OCI registry (token
      challenge, tags, manifests, blobs, pushing an artifact), and GitHub,
      GitLab and Forgejo (issues, pull requests, commits, releases), each
      held by cassettes. The OCI half is `lunarlight-oci`; the forge
      clients are `lunarlight-forge`, with TypeScript packages and no
      PHP (SPEC 2.3), a base
      that is `https` unless the caller allows plain `http`, Forgejo's
      labels by id, a GitLab project by its number and a GitLab release
      that says whether it is upcoming. The owner's choices: a token is asked for
      only at the registry's origin or a trusted one, kept until shortly
      before its `expires_in` by the `Clock`, and a manifest is read by
      its body's media type first.
- [x] **P8.19 `schedule` and Web Push.** (agent: `lunarlight-extractor`, M)
      Cron and quiet hours with their fire times in a zone across daylight
      saving; Web Push sealing (RFC 8291 over RFC 8188) through a
      key-agreement port in `crypto`, held by the RFC's vectors. Taken
      while the owner's answer is out: a time the clocks skip fires once,
      when they jump, and a time they repeat fires once, the first time;
      a day field that starts with `*` narrows nothing, as Vixie cron
      reads it; and push sealing is one port, `PushSealer`, beside
      `KeyAgreement`, as `Sealer` is. `schedule` has classes in the
      extension and a TypeScript package, and `webpush` a TypeScript
      package alone (SPEC 2.3); the extension's `crypto` seals a push
      message.
- [x] **P8.20 `vectors/pace/`.** (agent: `lunarlight-extractor`, S)
      Rust's `pace` writes the answers of its retrying as vectors: when a
      request is sent again, how long it waits, the waits `Retry-After` and
      the rate-limit fields name, and the deadline. The jitter is
      deterministic in the vectors, so every language gives the same waits.
      P8.10 holds TypeScript to them; PHP has no `pace` (SPEC 2.3).
- [x] **P8.21 Host names.** (agent: `lunarlight-extractor`, S) One strict
      DNS host-name grammar in `http`: labels as RFC 1123 and RFC 952 write
      them, the length bounds of a label and a name, IDNA A-labels taken as
      written, and a trailing dot read one way. `egress::hosts` uses it.
      The owner's choices: a rooted name equals the same name unrooted, a
      last label of `0x` and hex digits is refused, and a label with `--`
      is taken. Three egress boxes follow from it in Q11.
- [x] **P8.22 HLS playlists.** (agent: `lunarlight-bindings`, M) The
      TypeScript twin of `hls`, held to `vectors/hls/`, with its row in
      SPEC 2.3, beside the Rust reader and its vectors. PHP has none
      (SPEC 2.3).
- [x] **P8.23 `egress`: a pin list.** (agent: `lunarlight-extractor`, S)
      Pins read from a list, one per line, into a `Policy`'s pins, so that
      the old certificate and the new one both pass while a certificate is
      rotated. A `Policy` holds several pins, any of which passes.
- [x] **P8.24 `mail`.** (agent: `lunarlight-extractor`, L) A message
      written as RFC 5322 writes one, with its addresses, encoded words,
      folding and a plain-text body with an HTML alternative, and a
      sans-IO SMTP dialogue (RFC 5321) that hands out the bytes to send and
      reads the replies, so it runs over any stream and against a
      recording, with vectors. Attachments and inline parts, and the
      TypeScript package, are in the tree; PHP has none (SPEC 2.3).
- [x] **P8.25 Discord's Gateway and Slack's Socket Mode.** (agent:
      `lunarlight-extractor`, M) Each as a state machine that does no I/O:
      the greeting, the heartbeat, acknowledgements, resuming and
      reconnecting, the close codes that end a session, and the rate
      limit, with the WebSocket, the timer and the HTTP client left to the
      caller, with vectors. Its waits are `backoff`'s, at L0, and it has
      a TypeScript package and no PHP (SPEC 2.3).
- [x] **P8.26 ActivityPub.** (agent: `lunarlight-extractor`, M) The
      documents a server is found and known by (WebFinger, NodeInfo,
      actors), read within bounds as plain JSON; what an inbox checks of a
      delivery before anything reads it; and a delivery, a fetch and a
      discovery as requests sent by the caller's client, with vectors.
      It reads `Content-Digest` beside `Digest`, writes deliveries in
      `outbox`, and has a TypeScript package that reads keys through
      the `crypto` packages, and no PHP (SPEC 2.3).
- [x] **P8.27 Everything by default, a variant on request.** (agent:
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
- [x] **P8.28 A binding's twins land in its default.** (agent:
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
      Every tier is a subcommand, and the GitHub, Forgejo and GitLab
      wrappers and the presets are in the tree. Left: the first
      `check-vX` tag, which publishes the command with its pins packed
      inside it, and that release's version and SHA-256 in both wrappers.

---

## P9 — New components and modules (agent: per item)

What the projects that build on Lunarlight ask for next, each box with
the owner's choices, is in a file of its own part:

- [P9.1 to P9.63](.docs/todo/features.md): new components and modules.
- [P9.64 to P9.129, P9.157 to P9.162, P9.171, P9.172, P9.187 and P9.188](.docs/todo/adoption.md):
  what adoption needs.
- [P9.130 to P9.156, P9.163 to P9.170, P9.173 to P9.186, P9.189 to P9.199, P9.210 to P9.217](.docs/todo/growth.md): what a
  self-hosted application, its clients and its plugins need.
- [P9.200 to P9.207 and P9.218](.docs/todo/messages.md): what is said to a person, in
  every language.

---

## P10 — Moth, the framework above the kit (agent: per item)

- [P10.1 to P10.40](.docs/todo/moth.md): Moth's crates, hosts and parts.
- [P10.41 to P10.74 and P10.80 to P10.95](.docs/todo/moth-next.md): what
  Moth gains next, and what a web application's page needs.

---

## Release 0.1.0 (agent: `lunarlight-architect`)

The owner's answers of 2026-12-18 (Q-release):

- **When:** 0.1.0 is cut at the first sha that is green in both the push
  runs and the nightly sweeps (`ci`, `whole`, `fuzz`). From then on, new
  work lands as PRs, never pushed to main.
- **Where:** 0.1.0 is a GitHub release only: the tag, with the attested
  artifacts `release.yml` builds and an SBOM. No registry yet.
- **Credentials:** when registries come, CI publishes by trusted
  publishing (OIDC), with no long-lived tokens. The Go module keeps its
  deploy key (a module hosted in git has no OIDC), used only when the
  train names `go` among the registries (owner, 2026-12-18).
- **Cadence:** the train leaves on demand, when the owner starts it.
- **Version:** lockstep during 0.x, worked out by git-cliff from the
  conventional commits since the last tag: a breaking change bumps the
  minor, anything else the patch. The release PR shows it, and the owner
  may edit it before merging.
- **Merging:** PRs land by fast-forward after green (owner,
  2026-12-18): the branch is rebased onto main and signed again by the
  owner's key, and once its head's checks pass, main is pushed to that
  very head (`.github/scripts/land.py`), and GitHub marks the PR merged.
  GitHub's rebase-merge is not used: it writes the commits anew and drops
  their signatures. Main's ruleset requires linear history and signed
  commits; no merge button is needed. The nightly sweeps gate the train,
  not each PR.
- **Tooling:** a `train` workflow of our own, built on git-cliff and
  `release.yml`. It checks that the chosen sha passed the push runs and
  the nightly sweeps, then opens a release PR with the versions and each
  component's CHANGELOG. Landing that PR makes CI tag `vX.Y.Z`, and
  `release.yml` builds, attests and releases.
- **The train is a Lunarlight component.** It ships in the kit, so other
  projects can use it. Every answer above is its default, and each one
  can be configured: cadence, version rule, registries, credentials,
  merge style, who tags, and which runs gate a train.
- **Filling the head:** a train started by hand, a dry run's too, first
  starts each sweep and each day of whole that main's head lacks; the
  train has no schedule (owner, 2026-12-19). A dry run that waits for
  them ends well; a real run with no green commit fails.

- [x] The train in the kit: an ADR, then the configurable workflow and
      script with the defaults above, its tests, and a page in `.docs`.
- [ ] Main's ruleset: linear history, signed commits and the check
      `report` (ci.yml's gate) required, PRs landed by fast-forward
      (`land.py`, admins bypass), no merge button.
- [ ] The release branch's ruleset: the train's App alone pushes to it,
      as the `tag` job takes a release commit from the App's bot alone.
- [ ] Vectors green in every implementation (Rust, the bridge and the
      C ABI, the PHP extension, the Python packages, the Go module, the
      Swift package, the TS packages and the wasm build), and fuzzers run 1h each without a
      finding.
- [ ] Cut `v0.1.0` with the train as a GitHub release. The release puts
      both licences and `NOTICE.md` into each crate, Composer and npm
      package before it is packaged, and fails a package that lacks one, or
      a binary without the notices of its crates (`.github/scripts/licences.py`
      and `third_party.py`).
- [ ] Later: flip `publish = true` and publish crates, Packagist/PIE, npm,
      PyPI and the Go module by trusted publishing.
