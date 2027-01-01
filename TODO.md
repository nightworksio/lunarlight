# Lunarlight — TODO

The one working list: what is left to build. Each work package names the
agent that owns it (defined in `.claude/agents/`), what it reads first,
what it must deliver, and when it counts as done. Read `SPEC.md` and
`AGENTS.md` before any package.

Packages in the same phase can run in parallel, each on its own files in
the one checkout. Work lands as signed, atomic commits on `main`, each of
which builds, and is checked in batches before a push. A package's box is
ticked once its batch passes.

Quality comes first (the owner, 2026-12-13). An open Q box, a review finding
and a failing check are worked before any feature box starts, and a feature
box waits while one is open that its files touch.

After them, the feature boxes are taken by who can adopt them:

- what a project that adopts from git today asks for first, smaller before
  larger;
- the release's own work (P4.0) beside them;
- what a project waiting for the release asks for beside that, so it is
  built by then.

A box no project asks for is ranked among them by its size and worth.

Moth (P10) is ranked with the feature boxes by who can adopt it.

Where a package's code is lifted from is an internal note, not part of this
repository (AGENTS.md).

---

## Before a push

Pre-push checks: review the batch and fix every finding, then
`just before-push` (which runs vectors-touched, gitleaks over the range
and the PHP width check in `smoke`, and builds each commit), and no CI run
in progress. Build only in Lunarlight's own targets, and nothing below
12 GiB free.

Sonar: our check fails on any open issue and where SonarCloud's quality
gate fails, on a pull request and on main. A finding that is right as
written is marked Accepted in SonarCloud by the owner, with its reason;
the repository holds no list of them. CodeQL alerts 114–118 are false positives (owner,
2026-12-19).

The owner's setup for the release train is under Release 0.1.0 below.
It needs the release branch's ruleset, a GitHub App with `TRAIN_APP_ID` and
`TRAIN_APP_KEY`, and a dry run before 0.1.0.

---

## P2 — Engines

- [ ] **P2.8 `openid`** (agent: `lunarlight-webhook`). The rules an OpenID
      Connect ID token is held to, a component of its own at rank 0 of the
      engines that `webhook`'s Bot Framework, `signin` and `chat` read it
      through, with its vectors, a fuzz target and every twin.

---

## P4 — Bindings (agent: `lunarlight-bindings`)

- [ ] **P4.0 PHP is the extension alone.** (agent: `lunarlight-bindings`
      and `lunarlight-architect`, XL) Shared hosting and other hosts an
      application cannot add an extension to are out of scope (the owner), so
      PHP applications use `ext-lunarlight`, with no pure-PHP fallback for
      anything, `Secret` included. The extension registers every
      `Lunarlight\…` class in Rust: a plain value is a read-only property,
      and what holds a credential is a method. What two carriers carry goes
      through `bindings/bridge`, and the rest is wrapped over its crate. One
      Composer package, `nightworksio/lunarlight`, holds the stubs and
      requires the extension at its own version. Linux has thread-safe builds
      beside the others, and Windows has none. NativePHP is not served.

      In the tree: all of that, the suite as a cargo test, its coverage
      and mutants held on every change, and the classes of `webpush`,
      `toml`, `activitypub`, `gateway`, `mail` and `oauth`. Left: the
      classes of `forge`.

---

## P6 — More languages (agent: per item)

The bridge (P6.1), the C ABI (P6.3), Go (P6.4) and the WIT component
(P6.11) are in the tree. Python (P6.2) is ranked with the feature boxes,
for an SDK that needs it.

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
- The language slices are built by `lunarlight-bindings`, as the bridge,
  the C ABI and WIT are; a box's `lunarlight-languages` is that agent's
  work on a language.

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

- [ ] **P6.2 Python** (agent: `lunarlight-languages`). `bindings/python`
      (PyO3, abi3) and `packages/python/<component>`, with a `secret`
      package of the language's own. Wheels for manylinux and musllinux on
      x86_64 and aarch64, macOS arm64 and x86_64, and Windows x64, built by
      maturin and published with PyPI trusted publishing. Size: M. Left: the
      first upload, which `release.yml`'s `pypi` job makes from 0.1.0.
- [ ] **P6.7 JVM** (agent: `lunarlight-languages`).
      `packages/jvm/<component>`, for Java 11 and later, Kotlin and Android,
      over the core-wasm build compiled to JVM bytecode when the jar is
      built. The components Go has are there, with `hls`, `http`'s byte
      ranges and `schedule`. `release.yml` publishes them to Maven Central from
      0.1.0. Left: the namespace, the signing key and the environment `maven`,
      which the owner sets up by `.docs/guides/release-train.md`, and the
      first upload. A Panama FFM carrier for
      Java 22 and later is a second box, taken only if a benchmark asks for
      it. Size: L.
- [ ] **P6.9 Swift** (agent: `lunarlight-languages`). `lunarlight-c` as an
      XCFramework (iOS, iOS simulator, macOS) and an artifact bundle (Linux on
      x86_64 and aarch64), and `packages/swift`, which `release.yml` writes to
      a repository of its own, `lunarlight-swift`, from 0.1.0. Size: M. Left:
      that repository, its deploy key and the environment `swift`, which the
      owner sets up by `.docs/guides/release-train.md`, and the first release.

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

- [ ] **P7.5.1 `yaml`: the edits `toml`'s file has.** (agent:
      `lunarlight-extractor`, then `lunarlight-bindings`, M) A `Yaml` sets,
      puts, pushes, inserts an item at an index and takes one out; `Toml`
      also takes a key out of a table (`remove`), renames one (`rename`),
      empties a table or an array (`clear`) and writes a comment above a
      value (`comment`), and adds a key to a table by itself (`insert`).
      Each on `Yaml` in the same form, held to the old text event for event
      but for what it changes, in TypeScript and the extension's `Edit`
      too, with vectors.

---

## Q — Quality and architecture (agent: per item)

What a review of the committed code asks to change, from the architecture
down to names. The items are each in a file of their own part, by number,
so `grep -rn 'Q14.15' TODO.md .docs/todo` finds any box:

- [Q14.15, work reaches `main` green](.docs/todo/quality.md).
- [Q14.19, how `main` stays green](.docs/todo/ci.md).

---

## P8 — What the projects that build on Lunarlight need next (agent: per item)

Each item has at least two users among the projects that build on
Lunarlight, or one project that writes it in several languages. Several
copies inside one project earn a place too when they build on a component
Lunarlight has: they land as a module of that component, Rust only until
another language asks.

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
      releases, and it is built from what Q14 proves on Lunarlight first;
      the cassettes tier looks for the secrets of the variables a job
      names with `--secret-from`, beside the credential headers, in the
      directories named after `--` (CHECK-A); the presets are an npm and
      a Composer package of each release from 0.1.0 (CHECK-B); the text
      report is made inert in `lunarlight-check`, and doctor's `Text` is
      left as it is (TOOL-052). Every tier is a subcommand, and the GitHub,
      Forgejo and GitLab wrappers, the presets and their packing are in
      the tree. Left: the catalog of the command's own words (TOOL-100),
      written with `lunarlight-check messages --write`; the leak gate over
      a project's cassettes, a tier that waits for the owner's choice of
      the secrets it looks for; the first `check-vX` tag, which publishes
      the command with its pins packed inside it, and that release's
      version and SHA-256 in both wrappers.

---

## P9 — New components and modules (agent: per item)

What the projects that build on Lunarlight ask for next, each box with
the owner's choices, is in a file of its own part:

- [P9.207 and P9.218](.docs/todo/messages.md): what is said to a person,
  in every language.

---

## P10 — Moth, the framework above the kit (agent: per item)

- [P10.25 and P10.102 to P10.106](.docs/todo/moth.md): Moth's hosts and
  its first application.

---

## Owed to consumers before 0.1.0 (agent: per item)

What a consumer that builds on Lunarlight asks for before it takes 0.1.0.
Which consumer asks for each is an internal note. The first seven hold a
consumer's open work; the rest have a stand-in in the consumer until they
land. Where a consumer ranks them, the order is O1, O2, O3, O4, O9, O5
and O7.

- [x] **O1 `files-forge`: many files at one commit.** (S) A commit
      written through `Files` takes every file it is handed, not one at a
      time.
- [x] **O2 `moth-workers`: a build that waits in `serve!`.** (M) The
      Worker's entry waits for the application's build before the first
      request is answered.
- [x] **O3 `oauth`: OIDC userinfo and its `sub`.** (S) The userinfo
      endpoint read, and its `sub` held to the ID token's.
- [x] **O4 `forge`: an API below a path.** (S) A forge whose API is served
      below a path of its host, not at its root.
- [x] **O5 `forge`: App installation tokens renewed.** (M) `Api` renews an
      App's installation token before it runs out.
- [x] **O6 `forge` and `files-forge`: a commit's author.** (S) The author
      of a commit named by the caller.
- [x] **O7 `store`: several `Kv` keys at once.** (M) A write of several
      keys that lands whole or not at all, as a capability a backend
      declares.
- [x] **O8 `oauth`: metadata kept and read again.** (S) A provider's
      metadata held, and read anew when it goes stale.
- [x] **O9 `signin`: a limit per client on `Provider::begin`.** (S)
- [x] **O10 `forge`: a login with no addresses.** (S) A user read whose
      account shows no email address.
- [x] **O11 `forge`: `move_branch` forced only from a named commit.** (S)
- [x] **O12 `files`: an empty directory removed.** (S)
- [x] **O13 `files`: a walk that skips named directories.** (S)
- [x] **O14 `messageformat`: `Pseudo` keeps its ranges.** (S) Pseudo text
      written in the write and Laravel forms keeps the ranges of its
      arguments.
- [x] **O15 `moth-workers`: why a build failed, on the console.** (S)
- [x] **O16 `shots`: browsers in `/Applications`.** (S) A browser found
      where macOS installs it.
- [x] **O17 `facts`: a JSX comment covers the next line.** (S)
- [x] **O18 `dom`: focus, the address bar, storage and names.** (M) Focus
      put back after a draw, the address bar replaced rather than pushed,
      the browser's storage, and names said in the reader's language.
- [x] **O19 `facts`: tags inside `@verbatim` and tags named by an
      echo.** (S)
- [x] **O20 `moth`: `serve!` with no `wasm-bindgen` named.** (S) An
      application's manifest names no `wasm-bindgen` of its own.
- [ ] **O21 The 0.1.0 notes list each breaking change of the API.** (S)
      Among them `error.message()`, which is `to_string()`. Missing: the
      list, as nothing writes the notes of a first release in full.
- [x] **O22 `moth`: `App::answer_from`, or what takes its place.** (S)
- [x] **O23 `chat`: the server's roles on `Standing` and `Viewers`.** (S)
- [ ] **O24 `forge`: an orphan branch from `Files`, and more than 100
      files.** (M) Missing: a branch that is not there made through
      `files-forge`, whose one commit takes 100 files. `forge` itself has
      both.
- [x] **O25 `moth`: work tied to one answer.** (M) Bounded, a `503` when
      full, a deadline, and what a stop leaves undone said.
- [x] **O26 `moth` and `moth-tokio`: a job that wakes at a moment the
      application names.** (M)
- [ ] **O27 `gateway`: a driver over WebSockets, a timer and HTTP.** (L)
      Native, and inside a Durable Object. Missing: Slack's Socket Mode inside
      a Durable Object.
- [x] **O28 `store`: a SQL port over HTTP.** (M)
- [x] **O29 Scrubbed log lines outside Moth.** (M) A log line scrubbed of
      credentials by an application that does not run on Moth.
- [x] **O30 `moth`: a host for Azure Functions' custom handlers.** (L)
- [x] **O31 Terminal prompts with a secret unechoed.** (S) A prompt that
      reads a secret without showing it, and hands it over as a `Secret`.
- [x] **O32 `wrangler.toml` read for its crons and bindings.** (S)
- [x] **O33 `forge`: a listing read until the caller's rule stops it.**
      (S) `List::until` hands each page's items to a closure that answers
      go on or stop, and `Sought` tells whole, stopped or cut.
- [x] **O34 `catalog`: the most characters a message is.** (M) A `most`
      in `en.toml` that `check` holds every language to, counted on the
      longest variant with each argument's own `most`.
- [x] **O35 `catalog` and `said`: a length of time in words.** (S) In its
      largest whole unit, `an hour` or `3 days`, in English and Dutch,
      from the catalog's own messages.

---

## Release 0.1.0 (agent: `lunarlight-architect`)

The owner's answers of 2026-12-18 (Q-release):

- **When:** 0.1.0 is cut at the first sha that is green in both the push
  runs and the nightly sweeps (`ci`, `whole`, `fuzz`). From then on, new
  work lands as PRs, never pushed to main.
- **A candidate first:** `0.1.0-rc.1` goes to every registry, and 0.1.0
  after it, as nothing of the publishing can be rehearsed otherwise.
- **Languages:** every language has the release's version. Rust, PHP and
  TypeScript are complete, and Python, Go, Swift and the JVM are marked
  early, in one table of the README (`test_languages.py`).
- **Where:** every release from 0.1.0 publishes to every registry
  (owner, 2026-12-31): crates.io, npm, Packagist with PIE, PyPI, the Go
  module, the Swift package and Maven Central, beside the GitHub release
  with its attested artifacts and SBOM. `train.yml` names all seven;
  [publishing](.docs/guides/publishing.md) says what goes where.
- **Credentials:** crates.io, npm and PyPI take trusted publishing (OIDC).
  crates.io and npm set a trusted publisher only on what they hold, so a
  new crate or package is published by `CARGO_REGISTRY_TOKEN` or
  `NPM_TOKEN`, a secret of its environment set for that release alone.
  Go, Swift and the two PHP repositories take a deploy key each, the
  extension's release a token for that repository alone, and Maven
  Central its signing key and Portal token.
- **The first release:** crates.io creates five new crates at once and
  one more each ten minutes, so `crates-publish` is run again until all
  are there; PyPI takes three pending publishers at a time, so the `pypi`
  jobs go in rounds; then `trust.py crates` and `trust.py npm` set the
  trusted publishers, and both tokens are revoked.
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

- [ ] The release branch's ruleset: the train's App alone pushes to it,
      as the `tag` job takes a release commit from the App's bot alone.
      The App and the ruleset are there. Left: a train that runs on `main`,
      which none has.
- [ ] Vectors green in every implementation (Rust, the bridge and the
      C ABI, the PHP extension, the Python packages, the Go module, the
      Swift package, the JVM packages, the TS packages and the wasm build).
- [ ] Each fuzz target run for an hour without a finding. Left: a way to
      start it, as the nightly run gives each target two minutes.
- [ ] The owner's setup of the registries, as
      [publishing](.docs/guides/publishing.md) lists it. The environments,
      the mirror repositories and the names of their secrets are there.
      Left: the npm organization, the two tokens, PyPI's pending publishers
      in rounds of three, and that each key works, which no run has shown.
- [ ] Cut `v0.1.0-rc.1` with the train, to every registry, and ask each for
      what it holds.
- [ ] Cut `v0.1.0` with the train, to every registry. The release puts
      both licences and `NOTICE.md` into each crate, Composer and npm
      package before it is packaged, and fails a package that lacks one, or
      a binary without the notices of its crates (`.github/scripts/licences.py`
      and `third_party.py`).
- [ ] After `v0.1.0`: `trust.py crates` and `trust.py npm`, then the two
      tokens deleted from their environments and revoked.
- [ ] `@nightworksio/lunarlight-wasm` on npm: a package over what
      `bindings/wasm/build.sh default` writes, packed by `npm-package`. The
      docs install it from there.
- [ ] `lunarlight-testkit` on crates.io, so a port written outside the
      repository runs the conformance suites, and the docs' tests can be run:
      its suites read crypto's fixtures from outside its directory, which a
      package cannot hold. The docs install it from there.
