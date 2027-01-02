# Contributing

This page says what a contribution needs, how to check one before you push
it, and where the design is written down. A vulnerability is reported
privately, as [SECURITY.md](SECURITY.md) says, and everyone here keeps the
[code of conduct](CODE_OF_CONDUCT.md).

## Licence

Lunarlight is open source under the [MIT licence](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE), as its user chooses.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.

[ETHICS.md](ETHICS.md) says what we ask of whoever uses the code, and what
we do not help with. It is a request, and no term of a contribution.

## Setup

- **Rust through rustup.** `rust-toolchain.toml` pins the toolchain, with
  rustfmt, clippy, `llvm-tools-preview` and the `wasm32-unknown-unknown` and
  `wasm32-wasip2` targets, and rustup installs it on the first `cargo`
  command. The oldest supported toolchain, `rust-version` in `Cargo.toml`, is
  installed with `rustup toolchain install 1.98 --profile minimal`. A commit
  that raises it is `build(msrv)!:` while the version is 0.x, and `feat(msrv):`
  after, so that it goes out in a minor release and never in a patch.
- **[just](https://just.systems)** runs the gates.
- **cargo-nextest** runs the suite and **cargo-llvm-cov** measures it.
  **cargo-deny**, **cargo-audit**, **osv-scanner**, **typos**, **lychee**,
  **markdownlint-cli2**, **gitleaks**, **actionlint**, **zizmor** and
  **shellcheck** run the checks beside it, and **cargo-mutants** the
  mutants. A recipe whose tool is missing fails; none is skipped.

## The local gate

`just ci` runs what CI runs, all but the mutants, and stops at the first
failure. Run it before you push. Each step is a recipe of its own:

| Recipe | What it holds |
|--------|---------------|
| `just smoke` | the checks that take seconds and no build, before every push: formatting, spelling, Markdown, the line cap, gitleaks over what is not pushed, the workflows and scripts, the sign-offs, prettier, ESLint, php-cs-fixer and the width of a line over the extension's PHP and its stubs, and the vectors rule |
| `just fmt` | `cargo fmt --all --check` |
| `just clippy` | clippy, pedantic, with every warning an error, without and with every feature |
| `just test` | the suite under nextest with every feature on, the architecture tests among it, and the doctests |
| `just arch` | the architecture tests alone |
| `just coverage` | every line of the workspace run by the suite: the floor is 100% |
| `just msrv` | the default build and the suite with every feature on, on the oldest supported toolchain |
| `just wasm` | every core crate, and the `lunarlight` crate by its layers and by default, built for both wasm32 targets |
| `just deny` | licences, bans and sources of every dependency |
| `just advisories` | the advisories and yanked crates of every lockfile, by cargo deny and cargo audit, pnpm, npm and Composer |
| `just typos` | spelling |
| `just links` | every link in the Markdown, or with `--since origin/main` those a change adds |
| `just markdown` | markdownlint over the Markdown |
| `just lines` | no tracked file longer than 1000 lines |
| `just secrets` | gitleaks over every commit |
| `just signed-off` | a `Signed-off-by` line on every commit since the check began |
| `just workflows` | actionlint, zizmor and shellcheck over `.github` and the scripts |
| `just scripts` | the tests of the scripts that decide something |
| `just flags` | the flags the scripts pass to cargo-mutants and cargo-hack, asked of each without a build |
| `just vectors` | the shared vectors through every implementation that exists |

`just mutants` and `just fuzz` are not part of the local gate.

The mutants are part of CI, on every pull request and every push to `main`
over what it changed and over the whole workspace in a week of nights, and
too heavy to run before every push; `just mutants <crate>` runs one crate's.
CI deals a push's mutants over a shard for about every 150, up to 16, so a
push is kept under about 2400 of them, which `just mutants-count` counts
before it, without building anything.

Fuzzing needs a target and the nightly toolchain `.github/tools.json` pins,
which `.github/scripts/nightly.sh --install` installs.

`just ext <features>` and `just wasm <features>` are not gates: each builds
a variant of ext-lunarlight or of the wasm module with those features alone,
components or layers (`redact,webhook`, `engines`, or `default` for
everything), and says where it wrote it. `ext` needs what `php-ext` needs,
and `wasm` what `bindings/wasm/build.sh` names.

Two more are part of CI and not of the local gate, because each needs a
backend. Their tests are ignored unless they are asked for:

| Recipe | What it holds | What it needs |
|--------|---------------|---------------|
| `just postgres` | the Postgres adapter against a real server | a server the tests may do anything to: `docker run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=lunarlight postgres:17-alpine` |
| `just workerd` | the adapters for Cloudflare Workers inside workerd | node, Deno, Bun, `openssl`, and the `wasm-bindgen` of the version in `Cargo.lock`, which `just workerd --install` builds |

[`.cargo/mutants-wasm.toml`](.cargo/mutants-wasm.toml) lists the crates that
are glue to a host, workerd among them, and what each is tested in; a new one
is added there, and its tests are run in that host. Miniflare is
pinned in [`.github/workerd`](.github/workerd), with a lockfile.

Two of the gates count in a way worth knowing before you meet them:

- **Coverage is counted per function, in the test binary that covers it
  best.** A function's lines are all run by the unit tests, or all by the
  integration tests; a line only the other kind runs counts as missed, and
  `--show-missing-lines` does not name it. When the floor fails, `just
  coverage` names each line an instance misses and leaves the report in
  `coverage.txt`.
- **A mutant no test notices fails, and so does one whose tests time out.**
  Kill a survivor with a test. A mutant that cannot be noticed (it loops
  for ever, or it is the same program) is written out of the code: a loop
  gets a bound its tests reach, disjoint bits are joined with `+`. No
  mutant is skipped, in Rust or in TypeScript.

Beside CI's gate:

- SonarCloud analyses every push, and the `sonar` workflow fails while it
  holds an open issue;
- the `pins` workflow names each pinned CI tool and image with a newer
  release, weekly;
- CodeQL and the OpenSSF Scorecard run on every push to main.

While any of those or the gate is red on main, or a scheduled one did not
run in its window, the `red` workflow keeps one issue labelled `ci-red` open
that names each failed job, and closes it when all are green.

Each tool reads its configuration from the repository's root: `clippy.toml`,
`rustfmt.toml`, `deny.toml`, `typos.toml`, `lychee.toml`,
`.markdownlint.jsonc`, `.gitleaks.toml`, `.sonarcloud.properties`,
`.config/nextest.toml` and `.cargo/mutants.toml`. The tools CI installs are
pinned by version and SHA-256 in
[`.github/scripts/install-tool.sh`](.github/scripts/install-tool.sh).

## The rules a change is held to

[AGENTS.md](AGENTS.md) lists the five rules, and each is held by a test or a
CI step, so a change that breaks one fails rather than waits for a reviewer
to notice:

| Rule | Held by |
|------|---------|
| No component depends on one in its own or a higher layer | `lunarlight-arch`, over `cargo metadata` |
| No runtime in a core crate | `lunarlight-arch`, and the wasm32 builds |
| Nothing can print a secret | `lunarlight-arch`, over every derive in `src/` |
| Same answer in every language | `just vectors`, the vector format and schema tests, and the `vectors-touched` step on a pull request and on a push to `main` |
| No `unsafe`, no `unwrap`, `panic!` or `assert!` outside tests, no `#[allow]` | the workspace lints, and `lunarlight-arch` over every `src/` |

More rules of the workspace's shape are held the same way, over every
Cargo workspace the table lists as well as the root's:

| Rule | Held by |
|------|---------|
| Every dependency is declared in its workspace's `[workspace.dependencies]`, and a crate names it with `workspace = true` | `lunarlight-arch`, over every manifest |
| A core crate names an outside crate only where its layer's list in the table has it | `lunarlight-arch`, over `cargo metadata` |
| Only a crate the table allows carries a `clippy.toml` of its own, and it is the workspace's file less the bans the table lifts for it, under the crate's own reason | `lunarlight-arch`, over every `clippy.toml`; `cargo run -p lunarlight-arch -- clippy --write` writes them |
| A core crate's `js` feature builds for `wasm32-unknown-unknown` without a warning | `just wasm`, which asks `lunarlight-arch` which crates declare one |
| A component's Rust runner answers every vector in its directory, one that was just added among them | `lunarlight-arch`, over each `tests/vectors.rs` and the `build.rs` beside it |
| Every version written by hand is the root manifest's | `lunarlight-arch`, over the other workspaces' manifests, every `package.json` and `composer.json`, a `composer.json`'s requirement of the extension, and every engine-version constant of a TypeScript package |
| A crate's README is its crate doc, unless its row says it is written by hand, and every Composer and TypeScript package has one | `lunarlight-arch`; `cargo run -p lunarlight-arch -- readme <crate directory>` prints the README |
| The `lunarlight` crate re-exports every component, each behind a feature of its short name, on by default and in its layer's feature, has a part `<component>-<part>` on by default for each feature a component's crate makes optional, and names nothing else; a binding has every component it carries on by default and in its layer's feature | `lunarlight-arch`, over the manifests of the crates the table names as carriers and the `lunarlight` crate's root; `cargo run -p lunarlight-arch -- umbrella --write` writes the `lunarlight` crate's features, dependencies and re-exports |
| A TypeScript package keeps its own code where the module was built without its component | `bindings/wasm/vectors.sh`, which shows each single-engine module to the other engines' packages |

A new crate is placed in the table in
[`crates/lunarlight-arch/src/table.rs`](crates/lunarlight-arch/src/table.rs)
before it builds, and in the same commit
`cargo run -p lunarlight-arch -- umbrella --write` names a new component,
and a new feature of one, in [`crates/lunarlight`](crates/lunarlight).

That table is the one place that says which layer a crate is in, whether it
is a core crate or a runtime adapter, and which of the workspace's bans on
ambient I/O it lifts.

## How work lands

- **As atomic commits on `main`.** A commit is one change to one package,
  and the tree builds at every one of them. The local gate runs before a
  push, and the heavy checks (coverage, the mutants, the vectors in every
  language) run over a batch of commits before it is pushed. A package's
  box in [TODO.md](TODO.md) is ticked once its batch passes.
- **Each commit is built on its own.** CI's `commits` job runs `cargo check`,
  tests compiled, at every commit, in each Cargo workspace it touches. The
  next section says which those are.
- **A contribution from outside is a pull request,** held to the same
  checks, and its commits land on `main` as they are, rebased and not
  squashed.
- **Conventional subjects.** Every commit subject is
  `type(scope): subject`. The type is one of `feat`, `fix`, `docs`,
  `refactor`, `test`, `chore`, `ci`, `perf`, `build`, `style` and `revert`.
  The scope is optional and lowercase, and a `!` before the colon marks a
  breaking change. The scope is the component, and `git-cliff` groups a
  component's changelog by it ([`cliff.toml`](cliff.toml)).
- **Commits are signed.**
- **The body ends with your sign-off.** Its last line is
  `Signed-off-by: Your Name <you@example.com>`, certifying the
  [Developer Certificate of Origin](https://developercertificate.org/) for
  the change. `git commit -s` writes it, and `just signed-off` and CI
  refuse a commit without it.
- **An engine change brings its vectors.** A change to an engine's `src/`,
  or to its TypeScript package's, changes `vectors/<component>/` too, in
  the same push. A
  change that cannot alter an answer says so with a
  `Vectors: unchanged (<component>[, <component>...]), <why>` line in a
  commit message, which waives the components it names and no other.

## What a commit is built in

[`commits.sh`](.github/scripts/commits.sh) builds each commit, and
[`workspaces.py`](.github/scripts/workspaces.py) reads from the manifests and
the sources which Cargo workspaces it reaches:

| A commit that touches | is built in |
|-----------------------|-------------|
| `crates/`, the root's `Cargo.toml` or `Cargo.lock` | the root workspace |
| the Rust of `bindings/bridge` | the root workspace, and but for its tests `bindings/python` and `bindings/php` |
| the Rust of `bindings/c` or `bindings/wasm` | the root workspace |
| the Rust, manifest or lockfile of `bindings/php`, `bindings/python`, `fuzz`, a directory of `standalone/`, `examples/ci/rust` or redact's probe | that workspace |
| a file another workspace names in `#[path]` or an `include` macro | that workspace too |
| `rust-toolchain.toml` | every workspace |
| no source, such as a page of documentation outside `crates/` | none |

One thing it leaves to the checks of the whole push: a commit to a crate is
not built in the other workspaces that depend on it. A crate and its callers
in another workspace land as commits of their own, so such a workspace need
not build until the caller's commit.

A change to the bridge that breaks a caller in `bindings/php` or
`bindings/python` carries the caller's change in the same commit. A range that
reaches `bindings/php` needs a PHP with `php-config`, and libclang.

## Finding your way

- **[SPEC.md](SPEC.md) is the design** and [TODO.md](TODO.md) is the work.
- **[The decisions](.docs/adr/README.md)** give each choice a reasonable
  engineer could have made otherwise, the alternatives and why they lost.
- **[`vectors/README.md`](vectors/README.md)** defines the test vectors every
  implementation answers.

## Maintainers and decisions

- **There is one maintainer,** as [`.github/CODEOWNERS`](.github/CODEOWNERS)
  says.
- **Design is decided by ADR.** Until the first release is tagged, a changed
  decision is written in place in its ADR.
