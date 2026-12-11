# Lunarlight — TODO, Q: quality and architecture (agent: per item)

Part of [TODO.md](../../TODO.md), where the open phases are. Q11, the
decided follow-ups, is in [follow-ups.md](follow-ups.md), and Q15, the
review of 2026-12-11, in [review.md](review.md).

What a review of the committed code asks to change, from the architecture
down to names. Each item gives where (`path:line`), what is wrong and why it
matters, the change, the agent that owns it and a size (S, M or L). An item
marked **(owner)** changes a public API or waits on the owner's choice. Each
group is in order of impact.

## Q0 What the owner chose

Every **(owner)** item below is decided; take it as written here.

- **Q1.3:** a component-by-binding table in SPEC 2.3. `locale` and
  `messageformat` are pure TS packages the module carries no glue for,
  since crossing into it costs more than their work.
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
  ones, and a cassette reader whose limits a caller sets. Every `Limits`
  has one shape (2026-12-09): private fields, `new()` and `Default`, a
  setter for each limit named after it, a `most_<limit>()` getter, and
  `set`, `limit` and `NoSuchLimit` by name only where a binding hands
  limits over by name. It is done crate by crate with the twins, every
  caller fixed, starting with cassette, then lines, hls, sse and version,
  and an arch rule holds it once every crate has moved.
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

## Q1 Architecture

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

## Q2 API and cross-crate consistency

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

## Q3 Duplication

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
      `crates/lunarlight-ci/src/shown.rs:161`,
      `crates/lunarlight-testkit/src/mutate.rs:426` beside
      `lunarlight_lines::split`. Change: one `is_space` in `redact`'s
      `scan.rs`; each line splitter either calls `lunarlight_lines::split`
      with its `Ends`, or says in its doc comment why its rule differs.
- [ ] **Q3.5 The PHP and TS polyfills each hand-write the version the
      engine must have.** (agent: `lunarlight-architect`, S)
      `packages/php/bytes/src/Extension.php:21`, which every PHP package
      shares, `packages/ts/redact/src/wasm.ts:13`,
      `packages/ts/webhook/src/wasm.ts:15`,
      `packages/ts/statement/src/read.ts:10`. The engines answer
      `CARGO_PKG_VERSION` (`bindings/php/src/version.rs:28`), so the first
      release that forgets one of six literals turns its hand-off off without
      a failing test. Change: one test (in `lunarlight-arch`, which reads the
      root manifest) that every such constant, `package.json` and
      `composer.json` version equals `workspace.package.version`.

## Q4 The five rules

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

## Q5 Cross-language parity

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
      shared tables in `crates/lunarlight-<component>/tables.json`, which a
      Rust unit test writes (so it reads private constants) and fails on
      when it is stale, refreshed by testkit's `LUNARLIGHT_REFRESH_GOLDEN`,
      and which the PHP and TS tests read in place of `RustConstants`; not
      under `vectors/`, where every runner would read it as a vector. Taken
      under the owner's rule of the best design before a release.
- [ ] **Q5.4 SPEC promises PHP cassette replay for Guzzle and Symfony
      HttpClient, and there is none.** **(owner)** (agent:
      `lunarlight-bindings`, M) `SPEC.md:603`, `packages/php/cassette/src`.
      The package has its own `Http` and `Sent`, answered with the http
      package's `Response`, and no adapter to either client. Question: add PSR-18 and Symfony `HttpClientInterface`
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

## Q6 Tests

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

## Q7 Performance and safety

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

## Q8 Dependencies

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

## Q9 Docs and style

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

## Q10 Build and CI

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
- [ ] **Q10.4 SonarCloud holds 1097 open issues on `main`.** (agent: a
      fixer per language, L; **(owner)** for the quality profile)
      `.github/scripts/sonar-open.sh` fails on any open issue, so the
      `sonar` job has failed on every push. 650 are PHP formatting: S1808
      (234) asks for a layout `@PER-CS` in `packages/php/tools/format.php`
      forbids, such as an empty body's `{}` on the line of its signature,
      and S103 (416) is a line over 120 characters, which php-cs-fixer
      does not check. The rest are smells in TS (395 of them), Rust,
      shell and Python, and the RFC test keys in
      `crates/lunarlight-crypto/fixtures/` and the wasm binding's webhook
      tests, which the secret rules take for real ones. Change: S1808 is
      deactivated in the SonarCloud PHP profile, since the layout is
      php-cs-fixer's; a PHP line stays within 120 characters, which the
      PHP guard checks; a fixture that holds a published key is left out
      of the analysis by its file, as `.sonarcloud.properties` leaves out
      the others; every other issue is fixed in the code, and where a rule
      is wrong for code that is deliberate, the owner deactivates that
      rule in the profile, from a list with the reason for each. No
      `NOSONAR`, for the reason there is no `#[allow]` in `src/`. These
      are the defaults taken while the owner's answer is out; the profile
      is the owner's to change. The rules the code is right to break,
      for the owner to deactivate:
      - php:S1808: the layout is `@PER-CS`'s, `for (;;)` among it.
      - php:S101: a class is named as its standard spells it (`Base64`,
        `Ed25519`, `Mt940`, `Utf8`, `Mf1`, `U64`), several of them public
        and named so in Rust and TS too.
      - typescript:S9382: an `await` in a loop where the order is the
        point: an inbox's digests checked in order so the first refusal is
        the one told (`activitypub/src/inbox.ts`), a doctor's checks run
        one after another (`doctor/src/report.ts`), the tools' engines and
        workerd cases run one at a time.
      - typescript:S2301: a flag that is the PHP twin's (`json(indented)`
        in `doctor`) or that each caller works out from precedence
        (`within(parenthesised)` in `messageformat/src/forms.ts`, and
        `fold(folding, broken)` in `yaml/src/styles.ts`, whose callers
        each learn it from the white space they skipped).
      - typescript:S1940: `!(a <= b)` in `webhook/src/id-token.ts`, so a
        claim that is not a number is refused.
      - typescript:S2871: subtags sorted by code unit in
        `locale/src/likely.ts` and `locale/src/tag.ts`, which is the Rust
        crate's byte order; `localeCompare` is not.
      - typescript:S7758: UTF-16 units read as such where that is the
        point: a lead surrogate (`cassette/src/matching.ts`), UTF-16
        reordered into UTF-8 order (`redact/src/comparison.ts`), a lone
        surrogate counted as two bytes (`statement/src/own/text.ts`).
      - typescript:S4144: `Get` and `Create` in `forge/src/flow.ts` are
        alike by design, and a shared base would be public API.
      - typescript:S6564: `Day` in `statement/src/own/date.ts` names the
        `YYYY-MM-DD` form at each of its uses.
      - typescript:S5332: NodeInfo's schema relation is an identifier the
        protocol writes with `http:`, compared and never fetched.
      - pythonsecurity:S8707: `regenerate-cldr.py` reads the CLDR
        directory its maintainer names.
      - typescript:S7739, `then` on `SecretText` in `secret/src/text.ts`,
        is not on this list: it is the name the Rust and PHP twins use,
        and it makes a `SecretText` look like a promise, so
        `await secret` never settles. Its name is the owner's to choose;
        the recommendation is another name in all three languages.
      - S8786's end-anchored trims are a short loop copied into each TS
        package that has one, since `bytes`, where one copy would live,
        has 11 bytes of its budget left. The recommendation, for the owner
        to choose: raise the `bytes` budget by the loop's size and share
        it from there.

## Q12 The review of 2026-12-09

A review of the components that landed on 2026-12-08 and 2026-12-09 and of
the architecture across the tree. The owner's choices are written into
the items they decide.

- [ ] **Q12.1 `webhook` takes the crypto port.** (agent:
      `lunarlight-extractor`, M) `crates/lunarlight-webhook/Cargo.toml:31`
      names `lunarlight-crypto-rustcrypto` as a dependency and `check.rs:211`
      and `sign.rs:271` build it, where `signature`, `oauth` and
      `activitypub` take `&impl Verifier`. The owner's choice: `webhook`
      takes a `Verifier`, and a `Signer` behind `sign`, with the adapter a
      dev-dependency; and an arch rule lets a core crate name an adapter
      only as a dev-dependency.
- [ ] **Q12.2 Rule 1 holds TypeScript's dependencies too.** (agent:
      `lunarlight-architect`, S) PHP's `PackagesTest::refusal` refuses a
      `require` at or above a package's layer; nothing reads a TS
      `package.json`. Change: a `packages/ts/tools` test that mirrors it,
      with the layers read from `table.rs`.
- [ ] **Q12.3 A TS secret holds bytes.** (agent: `lunarlight-bindings`, M)
      `packages/ts/secret/src/secret.ts:35` holds text only, so the TS key
      constructors (`PrivateKey.fromPkcs8/fromPkcs1/fromSec1`,
      `SharedKey.of`, `AgreementPrivateKey.of`, `AuthSecret.of`) take a
      bare `Uint8Array`. The owner's choice: a `SecretBytes` in the secret
      package, which those constructors take as Rust and PHP take `Secret`,
      and beside which the four copies of `Held` become one.
- [ ] **Q12.4 crypto's refusals say what was refused.** (agent:
      `lunarlight-extractor`, S) A record size below 18 or a key id past
      255 bytes is `Unsealable`, documented as no random bytes or no
      cipher (`crypto/src/error.rs:143`), and `Refused` reads "not one this
      implementation signs or verifies with" for a point off the curve.
      Change: a bad coding is refused as a kind of its own, and `Refused`
      covers agreeing and sealing, in every language, with vectors.
- [ ] **Q12.5 `config` explains a YAML refusal as yaml does.** (agent:
      `lunarlight-extractor`, S) `crates/lunarlight-config/src/problem.rs:50`
      answers every `Kind::Yaml` as unreadable while turning on
      `yaml/problem`. Change: it hands the kind to yaml's explanation.
- [ ] **Q12.6 The twins name the same things alike.** (agent:
      `lunarlight-bindings`, S) PHP's `Lunarlight\Yaml\Limits` is Rust's and
      TS's `Options`; the public half of a key agreement is
      `publicHalf`, `agreementPublic` and `agreement_public`; the push
      constants are in core `crypto` in Rust and in the adapter packages in
      PHP and TS. Change: one name for each, the constants in `crypto`.
- [ ] **Q12.7 PHP `Agreement`'s plumbing is internal.** (agent:
      `lunarlight-bindings`, S) `packages/php/crypto-rustcrypto/src/Agreement.php`
      publishes `agree()`, which returns the raw agreed secret, and
      `private()`, an OpenSSL key that prints. Change: they move under
      `Internal\`.
- [ ] **Q12.8 A `Secret` is taken by value or by reference by one rule.**
      (agent: `lunarlight-extractor`, S) `PrivateKey::from_pkcs8` and
      `SharedKey::new` take it by value, the other constructors by
      reference. Change: by value where the bytes are kept as handed, by
      reference where they are copied, written in the crate doc.
- [ ] **Q12.9 A value a reader read does not print.** (agent:
      `lunarlight-extractor`, M) Rule 3: yaml's `Document`, `Node` and
      `Value` print a kind only, but `json::Value` derives `Debug`
      (`json/src/document.rs:372`), as do `xml`'s `Document`, `Attribute`
      and `Text` and `markdown::front::Field`, so `dbg!` of a token
      response prints the token. Change: a `Debug` of kind and span on
      each, with a test on each printer.
- [ ] **Q12.10 Error places and fields are answers the vectors hold.**
      (agent: `lunarlight-extractor`, then `lunarlight-bindings`, S)
      `config::Error`'s `at()` and `line()` and `schedule::Error`'s field
      are answered by all three languages and held by no vector. Change:
      config's error vectors answer `{error, at, line}` and schedule's
      `{error, field}`, and every runner follows.
- [ ] **Q12.11 The redact digests are vectors or run live.** (agent:
      `lunarlight-bindings`, M) `packages/ts/redact/test/rust/expected.txt`
      is a second parity channel, rewritten by hand when the crate's
      answers change. Change: each case behind a changed digest is a
      vector, and the comparison runs against the probe in CI.
- [ ] **Q12.12 Each crypto adapter package answers its own vectors.**
      (agent: `lunarlight-bindings`, S) PHP's core `crypto` runner answers
      the Ed25519 cases through the adapter, so the adapter's mutation run
      lacks them; TS's adapter answers them itself. Change: as TS does.
- [ ] **Q12.13 One conformance suite for the crypto ports.** (agent:
      `lunarlight-extractor`, M) `Signer`, `Verifier`, `Sealer`,
      `BoxSealer`, `KeyAgreement` and `PushSealer` each have `RustCrypto`
      and testkit's `FakeCrypto`, whose contract is prose. Change:
      `crypto_conformance` cases in testkit run against both and are
      offered to any adapter, as `files`, `kv`, `lease` and `sql` have.
- [ ] **Q12.14 A runner refuses a kind it does not know.** (agent: per
      runner, S) yaml's Rust and TS runners answer anything under `edit/`
      that is not `put/` as `set`; PHP schedule answers any input as a
      window, PHP codegen an unknown step as `dedent`, PHP push vectors
      fall through to `openedCoded`, and the TS crypto adapter answers any
      case outside `READS` as an Ed25519 check. Change: each names every
      kind and throws on the rest.
- [ ] **Q12.15 `Regions` is bounded and linear.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S)
      `config/src/region.rs:190` rescans and copies the whole text once
      per region of an owner, in all three languages, and takes no
      `Limits`. Change: `Limits`, one pass with a stack of open marks, and
      vectors of nested regions of one owner at the bound. Its doc
      (`region.rs:235`) says an open pairs with the first close of its
      owner, where every implementation drops it at any close: the doc
      follows the code, with a vector of a stray close between.
- [ ] **Q12.16 SPEC names every component, and says which have twins.**
      (agent: `lunarlight-architect`, S) `lunarlight-config` is in the
      table and TODO but not in SPEC, `l2.md` or the fuzz lists; five
      headings say "Rust only" of components with packages (`glob`,
      `yaml`, `sse`, `codeowners`), and yaml's and crypto's sections lag
      their code. Change: the docs, and an arch rule that SPEC 2.2's
      diagram, SPEC 2.3's table and each `lN.md` heading name exactly the
      table's components, "(Rust only)" exactly where there is no package.
- [ ] **Q12.17 Rule 4 holds at a pushed batch.** (agent:
      `lunarlight-architect`, S) AGENTS.md asks for vectors "in the same
      PR" and for one package per commit, which a component with twins
      cannot both keep. The owner's choice: every implementation passes
      the vectors at the last commit of a pushed batch, each commit
      builds, and `vectors-touched` checks the pushed range.
- [ ] **Q12.18 ADR-0008 names `schedule` beside `statement`.** (agent:
      `lunarlight-architect`, S) `schedule::Error` keeps the rule without a
      `Place`, as `statement` does.
- [ ] **Q12.19 Boxes that landed.** Q1.1, Q1.3, Q1.4, Q1.5, Q1.6, Q2.4,
      Q3.1, Q9.2, Q9.4 and Q9.5 are in the tree and are ticked with the
      first batch that passes. A sweep found these in the tree as well,
      ticked the same way: Q1.2, Q2.1, Q2.3, Q2.5, Q3.2, Q3.3, Q3.4, Q3.5,
      Q4.1 to Q4.9, Q5.1, Q5.4, Q5.5, Q6.2, Q6.3, Q6.4, Q7.1, Q7.2, Q8.2,
      Q9.1, Q9.3, Q9.6 and Q10.1 to Q10.3, Q8.1 once the advisories job is
      seen to run `composer audit`, and the follow-ups on markdown-rs's
      crash, one crypto stack, crypto's vectors, aws's suite and presigning,
      `Languages::shortened`, locale's refusal of text that is not UTF-8,
      egress's `Origins`, `NotAHost` and strict addresses, `FakeFiles`,
      http's `HEAD`, oauth's vendors and twins, the redact gate's twins, the
      `Shown` crate, credential words, and the TS hand-off.

## Q13 The duplication audit of 2026-12-09

What is written more than once and belongs in one place, found by a sweep
of every crate, package, binding and script. The owner's choices are in
the items they decide. Where an item names the instances of one already
in follow-ups, it adds to that item and does not replace it.

- [ ] **Q13.1 Where copies already disagree.** (agent:
      `lunarlight-bindings`, S) Each with a vector: PHP json counts a `\r`
      before `\n` as a line of its own (`packages/php/json/src/JsonError.php:37`;
      yaml's `YamlError.php:44` is right); PHP and TS oauth `Held` end a
      second before Rust's `Timestamp::MAX` (`Held.php:35`, `held.ts:18`);
      three TS decoders drop a leading U+FEFF (`json/src/parse.ts:40`,
      `http/src/structured.ts:71`, `activitypub/src/webfinger.ts:155`), with
      an ESLint rule that keeps `TextDecoder` in `bytes`; PHP and TS locale
      and redact quote as JSON where Rust writes `{:?}`; PHP locale reads a
      missing data file as empty (`Cldr.php:69`, `Registry.php:92`); and
      PHP `SigningKey` and `Checked` refuse one half of serialising.
- [ ] **Q13.2 markdown's front matter is yaml's.** (agent:
      `lunarlight-extractor`, M) `crates/lunarlight-markdown/src/front/yaml.rs:13`
      walks the YAML parser itself and `front/write.rs:66` writes values
      again. The owner's choice: front matter is read and set through
      `lunarlight-yaml`, so its refusals apply; the TOML path stays.
- [ ] **Q13.3 One rule for a setting's name that holds a credential.**
      (agent: `lunarlight-extractor`, S) `secret::withheld::names::is_secret`
      and `redact::Keys::settings` disagree (`USER`, `SESSION_ID`,
      `AUTH_MODE`). The owner's choice: one list in `secret`, its words
      and redact's endings, that redact builds from, with vectors in both.
- [ ] **Q13.4 A `jws` module in crypto.** (agent: `lunarlight-extractor`,
      M) JWS compact is read twice in webhook (`openid.rs:162`,
      `openid/id_token.rs:230`) and written in oauth
      (`assertion.rs:115`), and webhook's `Jwks` and algorithm names copy
      crypto's `JwkSet` and `Algorithm`. The owner's choice: `crypto::jws`
      (signing input, a bounded compact reader, verification through the
      `Verifier` port), which webhook and oauth use with crypto's own JWK
      and algorithm types.
- [ ] **Q13.5 `bytes` holds what PHP and TS write again.** (agent:
      `lunarlight-bindings`, M) The owner's choice: in each language's
      `bytes`, lines and places matching `Ends::All` and `Ends::Newline`
      (PHP writes it five times), time and calendar arithmetic (nine
      PHP copies, five TS), the strict JSON reader (four TS copies),
      bounded decimals, strict base64, data-file loaders and the PCRE
      results; PHP's Unicode lower-case table as a data file `bytes`
      ships; and the TS `bytes` budget raised once to about 2,500 bytes.
      TS http exports its trims and calendar for the packages above it.
- [ ] **Q13.6 One percent-encoder in each language.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, S–M) RFC 3986's
      unreserved rule is written in aws, ci, redact, doctor and mail beside
      `http::encode_segment`, four times in PHP and five in TS, with
      decoders in each. Change: a percent module in http in each language,
      a kept set and a lenient and a strict decoder; markdown's,
      structured fields' and ci's escapes stay their own.
- [ ] **Q13.7 JSON is written by `lunarlight-json`.** (agent:
      `lunarlight-extractor`, S) `activitypub/src/write.rs:14`,
      `oauth/src/assertion.rs:177` (`quoted` is `json::quote_into`) and
      `signature/src/proof.rs:601` write ordered compact JSON themselves.
- [ ] **Q13.8 PHP and TS take http's `Request` and one `Unanswered`.**
      (agent: `lunarlight-bindings`, L) gateway, oauth and activitypub
      each have a `Request`, and forge, gateway and cassette each a type
      for nothing answered. The owner's choice: they take the http
      package's, as Rust does, before 0.1.0.
- [ ] **Q13.9 Test helpers and fuzz harnesses use testkit.** (agent:
      `lunarlight-extractor`, S) Polling once is written in fourteen
      places beside `testkit::poll_once`, xorshift seven times, hex and
      base64 helpers in five crates, statement's `ymd` eight times (it is
      `jiff::civil::date`), and the fuzz harnesses copy `FakeRandom`,
      `FakeClock`, `poll_once` and a span check. The owner's choice: the
      fuzz workspace may depend on testkit; SPEC 2.2 says so.
- [ ] **Q13.10 WebCrypto is called from one place in TS.** (agent:
      `lunarlight-bindings`, M) Signing is written in
      `activitypub/src/keys.ts:105` and `oauth/src/signer.ts:126`, HMAC
      three times. The owner's choice: they call the TS
      `crypto-rustcrypto` package, and SPEC 2.3 says so.
- [ ] **Q13.11 One URL `led` and one base in Rust.** (agent:
      `lunarlight-extractor`, S) `led` is the same in
      `egress/src/redirect.rs:51` and `oci/src/flow.rs:50`, and
      `aws/src/endpoint.rs:107` re-reads what `http::Base` reads. The
      owner's choice: `Base` refuses a port above 65535 in every
      language, and keeps its byte-by-byte rule for a host's contents.
- [ ] **Q13.12 The Rust vector runners share their scaffolding.** (agent:
      `lunarlight-extractor`, then `lunarlight-architect`, S–M) 28 runners
      define the same `Vector` and 25 the same reader: one
      `testkit::vectors::Vector<I, E>` and `cases`, with the arch runner
      rule following.
- [ ] **Q13.13 The PHP binding's glue and the SQLite policy are each
      written once.** (agent: `lunarlight-extractor`, S) `PhpException`
      with `value_error()` eight times and the throw-or match five times
      in `bindings/php`; the extension-and-UTF-8 check six times in the
      PHP packages; which SQLite failures may work later, in
      `store-sqlite` and `store-js`.
- [ ] **Q13.14 Small things written twice.** (agent: per item, S) Hex by
      hand in `config/src/ours.rs:104` and `doctor/src/render/fingerprint.rs:77`;
      `[REDACTED]` written out in the PHP binding and three PHP classes;
      redact's `Spelling` without `named`; codeowners' two `space`; TS
      case folding beside `bytes.lower`; inline inspector hooks in
      gateway; host checks outside http in oauth, gateway and activitypub.
- [ ] **Q13.15 CI's scripts and workflows are written once.** (agent:
      `lunarlight-architect`, S–M) binaryen and Viceroy pinned in two
      places each; the wasm-bindgen check twice; PHP's macOS `DYLD` block
      three times; pnpm setup three times and the mutants job in two
      workflows.
- [ ] **Q13.17 What the twice-check found beside the audit.** (agent:
      per item, S each) The check over every function (each language's
      `twice.txt` lists today's copies, a reason above each group, and only
      shrinks) found copies the audit did not name. Rust: `read` four times
      in arch (manifests, readmes, source, spec), `kinds::text` and
      `runners::read`, `kinds::cases::collect` and `vectors::collect`,
      arch's `Scratch::write` and `root`; lookup `named` on eight types,
      which wants one trait or macro below the components; `Debug` of an
      error in feed, hls, json, xml and yaml, and `Error::new` in five;
      feed's `valid` and hls's `prefix`; gateway's and oauth's `is_code`;
      fastly-kv's copy of store-spin's key coding and its tests; bridge's
      and wasm's `failure::read`; http's `Challenge` and `Link` `parameter`
      and their errors' `kind`; crypto's `agreement::named` and
      `private::secret`; files-std's two `found`; facts' Blade and Vue
      `Reader::find` and `next`; the Spin examples' `answer`; forge's and
      oci's `Display` of an error; webhook's openid pattern tests copying
      glob's; facts' PHP and script `Reader::expression`; messageformat's
      runner `part` and the PHP extension's; markdown's `parse_as` and
      yaml's `documents`; crypto's `rsa` and `PublicKey::from_pkcs1`; oci's
      `Mount` and `Exists` `answer`. PHP: `VectorsTest::kind` four times,
      the `Limits` constructors of config and json and of sse and yaml,
      oauth's `tried` five times and its grants' `with`, `__clone` and
      `changed`, redact's `rules`, http's error constructors, gateway's
      `domains` and `helloWithin`, crypto's `of` and `fromBase64url`, the
      tests' catch helpers, and the tools' `packages` provider. TS:
      `trimmedEnd` and `cut` three times each, `shownAsJson` in json and
      oauth, gateway's `counted`, and the tests' `number`, `kind`, `thrown`
      and `canonical`. Each removed copy takes its line out of the list.
- [ ] **Q13.16 Alike, and kept apart on purpose.** The two `Forge` enums
      stay (both are L2), with a note that `named(other.name())` converts,
      as the owner chose; xml's and HTML's spaces, the escapes of ci,
      markdown, xml, yaml, TOML, codegen and shown, cassette's credential
      headers and arch's word list each follow their own definition.

## Q14 CI, measured on 2026-12-09

From fifteen `ci` runs on `main` and the other workflows: a push takes 34
to 48 minutes, PHP is the long pole (redact's guard runs its vectors four
times), and several failures were CI's own. The owner's choices are in
the items they decide.

- [ ] **Q14.1 `whole.yml` leaves room for pushes.** (agent:
      `lunarlight-architect`, S, before its first run on 13 December) The
      org runs 60 jobs at once across its repositories, and the weekly
      run's 182 jobs would hold them all for a day. Change: a nightly run
      of a seventh of the shards (`index % 7` is the weekday), with
      `max-parallel` of 24 for mutants and 8 for PHP, so the week still
      covers everything.
- [ ] **Q14.2 A mutant or a vector missed stays missed until it is
      fixed.** (agent: `lunarlight-architect`, M) Mutation and
      `vectors-touched` take `github.event.before` as their base, so what
      one push leaves is not asked of the next. Change: each tier's base is
      the merge base with the last commit on `main` where that job passed
      (`green-base.sh`, with tests), and superseded push runs are then
      cancelled.
- [ ] **Q14.3 `main` red is one issue.** (agent: `lunarlight-architect`,
      S) The owner's choice: a `ci-red` issue opened, updated and closed by
      a `workflow_run` workflow, and an hourly heartbeat that writes there
      when a scheduled workflow did not run in its window or a run ended in
      `startup_failure`; no outside push service.
- [ ] **Q14.4 Advisories are one job.** (agent: `lunarlight-architect`, S)
      A yanked serde turned five jobs red. Change: one `advisories` job
      over every lockfile, also run daily; the other jobs check bans,
      licences and sources only.
- [ ] **Q14.5 Fuzzing says what it ran.** (agent: `lunarlight-architect`,
      S) The nightly job built nothing for days. Change: one build, a
      four-way matrix, a failure when a target ran no input, a summary
      table, and the targets of a changed crate fuzzed on its push.
- [ ] **Q14.6 Each step of the TS job reports.** (agent:
      `lunarlight-architect`, S, then M) `check` chains its steps, so one
      failure hides the rest. Change: types, lint, format, test and sizes
      as steps that each run; then Stryker incremental on every push, as
      Rust and PHP mutate theirs.
- [ ] **Q14.7 CI checks its tools' flags.** (agent: `lunarlight-architect`,
      S) `--jobs` beside `--in-place` failed all eight shards. Change: the
      exact flag sets of cargo-mutants and Infection asked of each tool in
      the `scripts` job.
- [ ] **Q14.8 Sonar blocks what is new.** (agent: `lunarlight-architect`,
      S) Change: `sonar-open.sh` fails on an issue opened since the green
      base and on a rule whose count rises past `.github/sonar-baseline.json`,
      and reports the rules waiting on the owner (Q10.4) without failing.
- [ ] **Q14.9 CodeQL gates shipped code.** (agent: `lunarlight-architect`,
      S) The owner's choice: a `codeql-config.yml` leaves test code and
      fixtures out, said once with its reason, and an open alert in shipped
      code fails the report. The polynomial-ReDoS alerts in
      `packages/ts/schedule/src/cron.ts`, `http/src/link.ts` and
      `config/src/ini.ts` are fixed.
- [ ] **Q14.10 PHP builds the extension once and runs a job per
      package.** (agent: `lunarlight-architect`, M) Change: a build job per
      PHP version hands its variants to a matrix of packages, redact's four
      guard modes each a job of its own; and why the PHP redact twin takes
      148 seconds for 621 vectors is measured and answered.
- [ ] **Q14.11 Caches fit and fall back.** (agent: `lunarlight-architect`,
      S) 12.9 GB of caches against a limit of 10, keyed on `Cargo.lock` with
      no fallback. Change: `Swatinem/rust-cache`, saved from `main` only, a
      key per kind of build.
- [ ] **Q14.12 A push runs what it touches.** (agent:
      `lunarlight-architect`, M) Change: `lunarlight-arch affected <base>`
      names the crates, their twins and vectors a change reaches (everything
      when a shared input changes), the PHP, TS and vectors jobs follow it,
      and the nightly run takes everything.
- [ ] **Q14.13 A run's report, and the gaps against the bar.** (agent:
      `lunarlight-architect`, M) A final job writes a summary and
      `ci-report.json` of every job's findings, coverage and mutation logs
      are kept, and a weekly job sums durations; the docs are built with
      warnings denied, unused dependencies are refused, `publint` and
      `attw` check the TS packages, release builds run nightly without
      uploading, and releases carry provenance and an SBOM.
- [ ] **Q14.14 `just smoke`.** (agent: `lunarlight-architect`, S) The cheap
      checks in seconds and without a build (fmt, typos, markdownlint,
      line cap, gitleaks over the range, actionlint, zizmor, shellcheck,
      the scripts' tests, sign-offs, prettier and ESLint, php-cs-fixer and
      the width check, `vectors-touched` from a checked-in list of
      engines), run before every push and allowed to every agent.
- [ ] **Q14.15 Work reaches `main` green.** (agent: `lunarlight-architect`,
      M) Batches and Dependabot's updates go to `next`, where `ci`, `php`,
      `security` and `kit` run; `promote` fast-forwards `main` to the newest
      commit there they passed, over SSH with the deploy key `PROMOTE_KEY`,
      and `red` reports a `next` behind or apart from `main`. Until P4.0 the
      PHP packages' mutants and coverage hold no promotion (nightly in
      `whole.yml`). Left: `next` made, the first promotion seen, and the
      ruleset's bypass set to deploy keys alone (owner).
- [ ] **Q14.16 Data lives in one place each tool reads.** (agent:
      `lunarlight-architect`, S) Key material and published vectors live
      under `vectors/` or `**/fixtures/`, each with a README naming its
      source; gitleaks, typos, Sonar, markdownlint and the line cap leave
      out that one set, which a test holds equal.
