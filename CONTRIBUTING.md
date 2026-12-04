# Contributing

This page says what a contribution needs, how to check one before you push
it, and where the design is written down. A vulnerability is reported
privately, as [SECURITY.md](SECURITY.md) says, and everyone here keeps the
[code of conduct](CODE_OF_CONDUCT.md). Lunarlight is source-available under
the Hippocratic License 3.0, and a contribution is made under the same
licence; [NOTICE.md](NOTICE.md) explains what that means.

## Setup

- **Rust through rustup.** `rust-toolchain.toml` pins the toolchain, with
  rustfmt, clippy, `llvm-tools-preview` and the `wasm32-unknown-unknown` and
  `wasm32-wasip2` targets, and rustup installs it on the first `cargo`
  command. The oldest supported toolchain, `rust-version` in `Cargo.toml`, is
  installed with `rustup toolchain install 1.95 --profile minimal`.
- **[just](https://just.systems)** runs the gates.
- **cargo-nextest** runs the suite. **cargo-deny**, **typos**, **lychee**,
  **actionlint**, **zizmor** and **shellcheck** run the checks beside it.

## The local gate

`just ci` runs what CI runs, in the same order, and stops at the first
failure. Run it before you open a pull request. Each step is a recipe of its
own:

| Recipe | What it holds |
|--------|---------------|
| `just fmt` | `cargo fmt --all --check` |
| `just clippy` | clippy, pedantic, with every warning an error |
| `just test` | the suite under nextest, the architecture tests among it |
| `just arch` | the architecture tests alone |
| `just msrv` | the suite on the oldest supported toolchain |
| `just wasm` | every core crate built for both wasm32 targets |
| `just deny` | licences, advisories, bans and sources of every dependency |
| `just typos` | spelling |
| `just links` | every link in the Markdown |
| `just workflows` | actionlint, zizmor and shellcheck over `.github` and the scripts |
| `just vectors` | the shared vectors through every implementation that exists |

`just coverage` and `just fuzz` are not part of the gate. Coverage writes
`lcov.info`, and fuzzing needs the nightly toolchain and a target.

Each tool reads its configuration from the repository's root: `clippy.toml`,
`rustfmt.toml`, `deny.toml`, `typos.toml` and `lychee.toml`. The tools CI
installs are pinned by version and SHA-256 in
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
| Same answer in every language | `just vectors`, the vector format test, and the `vectors-touched` step on a pull request |
| No `unsafe`, no `unwrap`, no `#[allow]` | the workspace lints, and `lunarlight-arch` over every `src/` |

A new crate is placed in the table in
[`crates/lunarlight-arch/src/table.rs`](crates/lunarlight-arch/src/table.rs)
before it builds. That table is the one place that says which layer a crate
is in and whether it is a core crate or a runtime adapter.

## Commits and pull requests

- **One package per pull request,** and it ticks its box in
  [TODO.md](TODO.md).
- **Conventional subjects.** Every commit subject, and the pull request's
  title, is `type(scope): subject`. The type is one of `feat`, `fix`, `docs`,
  `refactor`, `test`, `chore`, `ci`, `perf`, `build`, `style` and `revert`.
  The scope is optional and lowercase, and a `!` before the colon marks a
  breaking change.
- **Commits are signed.**
- **The body ends with your sign-off.** Its last line is
  `Signed-off-by: Your Name <you@example.com>`, certifying the
  [Developer Certificate of Origin](https://developercertificate.org/) for
  the change.
- **Lifted code says where it came from.** A pull request that moves code in
  from Herald, Lemonfiber, Beatrax or Euclid lists what changed relative to
  the source.
- **An engine change brings its vectors.** A pull request that changes
  `redact`, `webhook` or `statement` changes `vectors/<component>/` too. A
  change that cannot alter an answer says so with a
  `Vectors: unchanged, <why>` line in a commit message.

## Finding your way

- **[SPEC.md](SPEC.md) is the design** and [TODO.md](TODO.md) is the work.
- **[The decisions](.docs/adr/README.md)** give each choice a reasonable
  engineer could have made otherwise, the alternatives and why they lost.
- **[`vectors/README.md`](vectors/README.md)** defines the test vectors every
  implementation answers.

## Maintainers and decisions

- **There is one maintainer,** as [`.github/CODEOWNERS`](.github/CODEOWNERS)
  says.
- **Design is decided by ADR.** An accepted decision changes only through a
  new ADR that supersedes it, linked both ways.
