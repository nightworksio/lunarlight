# The CI baseline for a project that builds on Lunarlight

Lunarlight's own gate is made of pieces any project can call: three
reusable GitHub Actions workflows, one for each language, with the
composite actions and scripts they run. A project calls them as Lunarlight's
`ci.yml` and `php.yml` do, and gets the same tiers, held to the same rules.

`kit.yml` holds each of them to a small project in `examples/ci` and to
twins of it that each break one tier, so a change to the kit that stops it
catching what it is meant to catch fails there first.

## What there is

| Workflow | For | Tiers |
| --- | --- | --- |
| `.github/workflows/kit-rust.yml` | a Cargo workspace | smoke, test, coverage, mutants, supply-chain, secrets, vectors |
| `.github/workflows/kit-ts.yml` | a TypeScript project installed with pnpm | the same |
| `.github/workflows/kit-php.yml` | a PHP project installed with Composer | the same; test runs on each PHP and each group of a list |

Each tier is a job, named `<caller> / <tier>` in a run:

- **smoke** builds nothing: the spelling (typos), the repository's
  workflows (actionlint and zizmor) and scripts (shellcheck), and the
  project's own fast commands, `cargo fmt --all --check`, `tsc --noEmit` or
  `composer validate --strict` by default.
  zizmor asks GitHub as well only at times; see
  [What zizmor asks GitHub](#what-zizmor-asks-github).
- **test** runs the suite.
- **coverage** fails under a floor of lines, 100 by default.
- **mutants** fails while a mutant of the change survives (cargo-mutants,
  Stryker or Infection); see [Mutants](#mutants).
- **supply-chain** reads the advisories of every lockfile git tracks, and
  for Rust the bans, licences and sources cargo-deny checks; see
  [Advisories](#advisories).
- **secrets** runs gitleaks over the history.
- **vectors** starts the project's vector runner over each component it
  names and holds its report to the files, as
  [vectors/README.md](../../vectors/README.md#a-runner) says a runner must
  report.

Every tier's commands are an input with the plain use of the tool as its
default, so a project hands its own where it has them, as Lunarlight does.
The tools the kit installs are pinned by version and by the SHA-256 of their
release in `.github/tools.json`, which `.github/scripts/install-tool.sh`
installs from.

It installs the build for Linux on x86_64, or the one a pin's
`platforms` lists for the system `uname -sm` names, and refuses a tool
with no build for the system.

## Calling the kit

Pin the kit by a commit of Lunarlight:

```yaml
jobs:
  rust:
    permissions:
      contents: read
      actions: read
    uses: nightworksio/lunarlight/.github/workflows/kit-rust.yml@<commit>
    with:
      tiers: smoke test coverage mutants supply-chain secrets
```

Each call's first job, `<caller> / kit`, finds the repository and the
commit the workflow was called at in the run's list of the workflows it
calls, and every other job checks the kit's actions and scripts out from
there. They are always the ones of the workflow that runs them: no input
chooses the code a job runs, so no run started by hand can have a job run
other code where it writes the caches the default branch restores.

The job's name is the `caller` input, `rust` by default, `ts` and `php` for
the other two; a project that names its job otherwise hands its name as
`caller`, since the mutants and vectors tiers read the runs of their own
jobs by it. `actions: read` lets the kit job read the run, and those tiers the runs
and their artifacts.

The inputs a project reaches for first:

- `working-directory`, where the project is in the repository;
- `before`, commands every tier's job runs before its checks;
- `variables`, `NAME=value` lines set for every tier's commands;
- `<tier>-setup`, what the supply-chain, vectors, coverage and mutants
  tiers set up beside Rust: `php`, `php-ext` (PHP with `php-config` and
  libclang, for a project that is a PHP extension), `node` and
  `node-modules`;
- `<tier>`, the tier's commands, one to a line, each run whatever the one
  before it said, the tier failing after all of them where one failed;
- `vectors-runner`, `vectors-directory` and `vectors-components`, the
  runner and the components it answers; with no directory, Lunarlight's
  vectors at the kit's commit are the ones held to, so the pin of the kit
  is the pin of the vectors too;
- `continue-on-error`, under which every job passes and the workflow's
  outputs say how each tier ended, `<tier>` its outcome and
  `<tier>-failed` the steps that failed in it.
- `pull-request-base`, a commit a push's run is held against as a pull
  request's is against its base: for a branch checked before its pull
  request is opened, as Lunarlight's `preflight/*` branches are.

The projects in [examples/ci](../../examples/ci) are each called with every
tier in `kit.yml`, and are the smallest shape of a project that passes them:
one function, its test, a runner of its own vectors, and the tools' own
configuration.

## Advisories

An advisory is judged by the change it is read beside. The supply-chain
tier's default command, `advisories.sh --since "$BASE"`, fails for one the
change brings, and tells one that was there already as a warning and in the
job's summary. So an advisory published today turns no pull request red
that has nothing to do with it.

| Run | Fails for |
| --- | --- |
| a pull request | what it brings, against its base |
| a push | what came since the last push where the tier passed |
| a schedule, one started by hand, or `everything` | every advisory |

A project therefore needs a scheduled run that calls the tier, since that
is the run that fails for an advisory nobody's change brought. Lunarlight's
is `ci.yml`'s nightly run: the `ci-red` issue names what it found, and the
release train takes no commit that run did not pass on.

One was there already where nothing the reading reads changed, or where the
same reading of `BASE`'s own tree names it too. A yanked crate counts as an
advisory. A reading that fails and names nothing, as where a registry did
not answer, is made up to three times.

A project that hands its own `supply-chain` commands is given `BASE` too,
and `advisories.sh` without `--since` fails for every advisory on every run.

## What zizmor asks GitHub

Some of zizmor's audits ask GitHub: the advisories of the actions the
workflows use, and what a pinned commit or its tag is. The answer changes
with no change to the project, so the smoke tier asks only where a change
could have brought what it finds (`kit-zizmor.sh`).

| Run | zizmor |
| --- | --- |
| a pull request or a push that touches a workflow, an action, Dependabot's configuration, zizmor's own or `.github/tools.json` | asks GitHub |
| any other pull request or push | reads offline, by every audit that asks nobody |
| a schedule, one started by hand, or `everything` | asks GitHub |

A push is held against the last push where the tier passed, so an action
with an advisory that landed fails each push until it is gone. A project
needs a scheduled run that calls the smoke tier, as it does for the
advisories of its lockfiles.

## Mutants

A pull request mutates the lines its diff adds, against its base. Pushed
again, it tests what no earlier run of it proved, and what the push since can
have altered; see [A pull request pushed again](#a-pull-request-pushed-again).

A push's mutants converge, however big the push is. Each push takes:

- the mutants of its change since the last push that kept a ledger;
- the mutants that push left unproven and no run has proven since.

It takes the change's first, up to what the shards test in their time (16
shards of about 150); the rest is carried to the next push. A project whose
mutants each take longer to build and test sets a smaller
`mutants-per-shard`, and one whose runners take more jobs at once a larger
`mutants-most`, up to the 256 jobs GitHub makes of one matrix.

A mutant is proven when a test caught it or it does not build. One that
was missed, that timed out, that a cancelled shard never reported, or that
was carried, stays in the ledger. The push keeps the ledger as the artifact
`<caller>-mutants-ledger`, and it keeps the tier red, named in the job's
summary, until a run proves it.

The summary and the tier's first error say how many mutants are carried
and how many the ledger holds, of what one push's shards test. A ledger
that holds more than that is an error of its own: no one push can prove
it, and it grows while pushes bring more than they prove. The `ci-red`
issue lists that count first.

A mutant on a line a later change touches is made anew from the change. A push
with no ledger to read, such as a project's first, takes the change since the
last commit where its mutants passed.

A run that mutates elsewhere, as Lunarlight's nightly share of every mutant
does, keeps what it proved as `<caller>-mutants-ledger-proven`. The next push
takes those off what is carried, where `mutants-proven-by` names that run's
workflow and nothing below `.github` changed since.

What a pull request's runs proved counts on the branch it lands on: a push
takes it off its own change before it counts what it can test, by the same
rules as [a pull request pushed again](#a-pull-request-pushed-again). So a push
that lands checked work tests what no run has proven, whatever the runs before
it left red.

The bases job deals the mutants a run takes round-robin over the shards,
and each shard's command is handed its own names alone, in the file
`MUTANTS_SELECTED` names: cargo-mutants compiles every name it is handed
into one expression, which it fails to compile for a few thousand.

`kit-mutants.sh` hands them on as `--re` patterns and as `--in-diff` of a
diff that adds the lines they are on: cargo-mutants 27 applies `--re` to
every mutant but one that deletes a field of a struct expression, and the
diff keeps those to the shard's own lines.

`SHARD` and `SHARDS` are 0 and 1
in a shard, so a `mutants` command that deals by `--shard
"${SHARD}/${SHARDS}"` takes its names whole.

Each test a shard runs is held to a bound of memory, 2 GiB by default.
`kit-mutants.sh` runs the command under `bounded.sh`, which makes `prlimit
--data` cargo's runner of the host's target, so the bound is each test
process's own and not the build's.

A mutant that makes a test allocate without end fails that test, and is
caught, rather than starve the runner: a runner lost so uploads nothing,
and every mutant of its shard would go unreported.

`MUTANTS_MEMORY` in `variables` sets another bound in bytes, or
`unlimited`. The bound holds the unmutated baseline too, so a sound test
that needs more fails every shard rather than pass a mutant. A runner of
the host's target set in the environment leaves the tests unbounded, and
one set in `.cargo/config.toml` gives way to the bound in a shard.

Lunarlight's own `mutants.sh` leaves the glue `.cargo/mutants-wasm.toml`
lists, which compiles for a wasm target alone, out of the host's run. It
mutates that glue in a run of each crate's own, built for its target and
tested in its host: Node, workerd, Deno, wasmtime or Spin. Each file is
mutated by one run, and its outcomes land below the shard's `mutants.out`,
where the ledger reads them.

This is the Rust tier. The TypeScript and PHP tiers mutate the change since
the last commit where their mutants passed, or since a pull request's base.

The TypeScript tier runs its commands in `mutants-shards` jobs at once, 1
by default, `<caller> / mutants shard <index>`, each with `SHARD`, its
index from 0, and `SHARDS`, the count, in the environment, so a project
whose mutants are more than one job tests in `mutants-minutes` gives each
shard its own files.

`mutants-plan`, a command that reads `EVENT`, `BASE`
and `SHARDS`, prints the shards that have something to mutate as a JSON
list, so a change starts only those; with none, every shard starts.
`<caller> / mutants` is their one answer: it fails where a shard failed or
reported nothing, as one cancelled or timed out reports nothing.

### A pull request pushed again

Each run of a pull request keeps what its own shards proved, as
`<caller>-mutants-ledger-pull`, even when it is cancelled. The next run takes
what no earlier one proved, which is what was missed, what timed out and what
a shard never reported, and what the change since can have altered.

An earlier run counts only where its code lands and its tree is known:

- its commit is in the pull request's history, so a forced push that drops
  the commit drops the proof, and a fork's run is never read;
- it is a pull request's run of the workflow that calls the kit, as GitHub
  and not the artifact says;
- the merge it says it checked is its own: GitHub answers that its parents
  are a commit of the base and the run's head, and git makes the same tree of
  merging the two;
- nothing below `.github` differs between that merge and this run's, and a
  workflow both call from another repository is at the same commit, so a
  proof that CI code since reverted wrote is never taken. This is the kit's
  rule for every caller, whatever `mutants-reached` prints.

What changed is the difference between that merge and this run's, so a base
that moved counts as a change. Where the merge cannot be had, or what changed
cannot be told, the run proves nothing. With no run that counts, the whole
change is taken. The push that lands the change judges each earlier run by the
same rules, and no run hands on what another proved.

**What this does not hold off.** A shard builds and runs the code under test,
so that code could write an outcome of its own. It can claim no mutant its run
was not handed, as a proof keeps the names of the run's selection alone, but it
could call one of those caught. The same code could fake the run it is in, so
remembering a proof adds no way in: who may push a branch to the repository is
trusted with what its tests say, and a fork's runs are never read.

A proof of a mutant counts where both of these hold:

- nothing changed the function it is in, which `kit-since.sh` asks as it does
  for a push;
- nothing that changed can make its tests answer otherwise, which the
  project's own `mutants-reached` says.

`mutants-reached` is a command run at the repository's root with `BASE`, the
merge the earlier run checked, and with no token. It prints where the mutants are that are tested again,
each line the start of a path as the mutants name their files, and `.` for all
of them. With none given, any change at all takes the whole again.

Lunarlight's is `affected.py --mutants <tier>`:

- `rust` names each crate the change reaches through what it depends on;
- `php` and `ts` take every mutant again where the change reaches their suite
  at all, since any test of it may be the one that catches a mutant;
- a new file of tests or a new vector takes none again, since every test there
  was stays as it was. So a survivor is cheapest to kill in a test file of its
  own: an edited one takes the crate's or the extension's mutants again.

A push to the default branch is held to the first rule alone. What a later
change to a test lets through there, the nightly share of every mutant finds.

The TypeScript tier tests lines and not named mutants, so it keeps which
shards passed. Such a shard is passed over where the base is the same commit
and `mutants-reached` prints nothing. Where every shard is, none starts, and
`<caller> / mutants` passes. The PHP tier is held to the same as one shard.

### What a mutant of ext-lunarlight costs

Run 52971812947 took 1,794 mutants over 16 shards of 112, 68 minutes each:

| Part | Time |
| --- | --- |
| the unmutated baseline, once a shard | 6 minutes |
| a caught mutant built, the median | 31 seconds |
| a caught mutant tested, the median | 17 seconds |
| a mutant that does not build | 8 seconds |

About 45 of the 68 minutes were builds and 22 were tests. Three things hold
that down, and until a run shows by how much, the measured times are the
estimate the shards are sized by:

- a mutant is built by the `mutants` profile of `bindings/php/Cargo.toml`,
  without debug information, which each link would read and write;
- its PHP suite ends at the first failure (`vectors.sh --first`), which
  cargo-mutants asks for through `bindings/php/.cargo/mutants.toml`, and the
  suite's own run still tells every failure;
- one PHP answers for every version the extension registers.

The linker is the toolchain's own `lld`, its default on
`x86_64-unknown-linux-gnu` since Rust 1.90, as that version's
[release notes](https://github.com/rust-lang/rust/blob/main/RELEASES.md#version-1900-2025-09-18)
say ([rust-lang/rust#140525](https://github.com/rust-lang/rust/pull/140525)).

The library is built as an `rlib` beside the `cdylib` because cargo builds it
before its tests only then.

## lunarlight-check

`crates/lunarlight-check` is the same baseline as one command, for a
machine and for any CI: `lunarlight-check <tier>`, each tier run as the
kit runs it.

- `smoke` runs typos, actionlint and zizmor, shellcheck over every script
  git tracks, and the project's own commands after `--`.
- `test` runs the project's commands after `--`, or `cargo test
  --workspace --all-features --locked`.
- `coverage` holds the lines the suite runs to a floor, 100% by default,
  a line counting as run where any instance of its function runs it, as
  `coverage.sh` holds Lunarlight's: the suite runs under `cargo llvm-cov`,
  or under the project's commands, which leave the lcov report
  `--report` names below the project, and `kit-coverage.py` reads it.
- `mutants` runs `cargo mutants --workspace --no-shuffle --in-place`, or
  the command after `--`, over the change since where HEAD parts from
  `--base`, or over everything, by `kit-mutants.sh`, each test held to a
  bound of memory, and names each mutant missed or timed out.
- `fuzz` runs each target of the project's `fuzz/Cargo.toml` for
  `--seconds`, 60 by default, or those the change since `--base`
  reaches, by `fuzz.sh`, the script Lunarlight's fuzz workflow runs.
- `supply-chain` runs `cargo deny --locked check bans licenses sources`
  and `advisories.sh` over every lockfile git tracks.
- `secrets` runs gitleaks over the history, or the commits `--log-opts`
  names, by `kit-secrets.sh`, the script the kit's secrets action runs.
- `vectors` starts the runner `--runner` names over each component after
  `--`, and holds its report to the files of `--directory`, `vectors` by
  default, by `kit-vectors.py`.
- `messages` checks each catalog of the project's messages, a `messages`
  directory with a `catalog.toml`, and holds the code beside it to what
  its messages are written as, which `--write` writes. A message that is
  stale, not translated or not approved warns, and fails with `--strict`.
  `--since <tag>` fails where an id of that version is listed nowhere.
- `install -- <tool>...` installs the tools a tier runs at their pins,
  by `install-tool.sh`, for a CI with no action of the kit's.

Each check runs whatever the one before it found. A tool the kit's
`.github/tools.json` pins is held to its pinned version before it runs;
the command carries that manifest, and `--manifest` names another, in
which a pin with no SHA-256 is refused.

It reads the job through `lunarlight-ci` and reports through
`lunarlight-doctor`:

- text;
- annotations on GitHub, Forgejo and Gitea Actions;
- the step's summary, where the CI names a file for one;
- SARIF, where `--sarif` names a file;
- GitLab's Code Quality report, where `--code-quality` names one.

It says them in English, or in Dutch where `--language nl` or the variable
`LUNARLIGHT_CHECK_LANGUAGE` asks for it. Ids, fingerprints and exit codes are
the same in both.

It exits 1 where a check failed, and 2 where it could not look or could
not write what it found.

What a tier of the kit's workflows and the command both do is written
once, in the kit's script, and the command carries the scripts of the
commit it was built from, so a project needs no checkout of the kit.

Each `check-v<version>` tag releases the command, built by
`check-release.yml` with `.github/scripts/check-release.sh`, for Linux
on x86_64, linked statically against musl, as
`lunarlight-check-<tag>-<target>.tar.gz`, with an attestation and its
SHA-256 beside it.

It is built for no other system: cargo-mutants and cargo-fuzz release
no build for arm64, so their tiers could not install them there.

A pull request or a push to main that changes the command, its release
script, the workflow or the lockfile runs the release's dry run: the
build packed and what a release would hold named, with nothing released,
so a build a tag needs is known to work before the tag is pushed.

A CI with no action of the kit's runs the command from a wrapper in
`crates/lunarlight-check/wrappers`, which installs the archive for Linux
on x86_64, held to the SHA-256 the project pins beside its version,
installs each tier's tools with `install`, and runs each tier in a job
of its own; on a runner of another machine the job stops, saying so.

`forgejo.yml` is the workflow a project copies into
`.forgejo/workflows/`, and `gitlab.yml` the file a project's
`.gitlab-ci.yml` includes by the commit of Lunarlight it pins; its jobs
write `--code-quality` reports, which GitLab shows on a merge request,
and run in a merge request's pipeline and in a branch's where no merge
request is open.

The configurations of the tools, for a project to extend, are in
`crates/lunarlight-check/presets`:

- gitleaks' rules;
- the nextest profiles the tiers ask for;
- a Renovate preset that pins every action by its commit, in
  `.forgejo/workflows/` too, and raises `LUNARLIGHT_CHECK_VERSION` in a
  wrapper with each `check-v` release.

From 0.1.0 each `check-v` release carries them as an npm package and a
Composer package, `lunarlight-check-presets`, which a project installs
from the release's address. A project may instead take a file from the
commit of Lunarlight it pins, as the presets' README shows.

The `check-wrappers` workflow runs every job of both wrappers over the
kit's Rust project in `examples/ci`, as a branch's first push, and the
mutants job as a GitLab merge request and a Forgejo pull request too,
with the command built from the commit in place of the release.

It runs them over the project's twins too, each laid by `prepare.sh` as
`kit.yml` lays it. The job of the tier a twin breaks must fail with the
one check meant, read from the SARIF or Code Quality report it writes,
and the jobs of the tiers it passes must pass.

It runs wherever
what the command is built from changes: the command and its wrappers,
the scripts and pins it carries, the crates it depends on, the lockfile,
or that project.
