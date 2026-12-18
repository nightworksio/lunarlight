<h1 align="center">
  <img alt="Lunarlight: a pixel-art crescent moon whose dark side is a frame of tiles, one of them lit, beside the word Lunarlight" src=".docs/brand/lunarlight.svg" width="600">
</h1>

<p align="center">
  <strong>Independent building blocks in Rust, with the same engines in PHP and TypeScript.</strong>
</p>

<p align="center">
  <a href="https://github.com/nightworksio/lunarlight/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/nightworksio/lunarlight/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/nightworksio/lunarlight/actions/workflows/codeql.yml"><img alt="CodeQL" src="https://github.com/nightworksio/lunarlight/actions/workflows/codeql.yml/badge.svg?branch=main"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/nightworksio/lunarlight"><img alt="OpenSSF Scorecard" src="https://api.securityscorecards.dev/projects/github.com/nightworksio/lunarlight/badge"></a>
  <a href="#licence"><img alt="Licence: Hippocratic 3.0" src="https://img.shields.io/badge/licence-Hippocratic%203.0-blue"></a>
  <a href="Cargo.toml"><img alt="MSRV" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fnightworksio%2Flunarlight%2Fmain%2FCargo.toml&amp;query=%24.workspace.package%5B'rust-version'%5D&amp;label=MSRV"></a>
</p>

Lunarlight is a set of independent components for the parts every
application ends up writing and few get right. The engines are Rust, and
the same engines answer in PHP, TypeScript, C, Python and Go.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Why Lunarlight

- **Secrets that cannot be printed.** A type that holds a credential
  redacts its `Debug` and `Display`, and serialising it needs an explicit
  `expose`.
- **One answer in every language.** Shared [test vectors](vectors/README.md)
  hold Rust, PHP, TypeScript and the rest to the same answers.
- **Native, Workers and Spin.** Every core crate builds for `wasm32`, so
  the same code runs on each.
- **Take one, a few or all.** Each component stands on its own in a layer
  a test holds, nothing is set up at startup, and none shapes your app.
- **Moth on top.** [Moth](.docs/spec/moth.md) is a framework built from the
  components: one application on any host. Nobody has to take it.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> The components

| Layer | The most used |
|---|---|
| base | [`secret`](crates/lunarlight-secret/README.md) · [`clock`](crates/lunarlight-clock/README.md) · [`backoff`](crates/lunarlight-backoff/README.md) · [`glob`](crates/lunarlight-glob/README.md) |
| values | [`http`](crates/lunarlight-http/README.md) · [`problem`](crates/lunarlight-problem/README.md) · [`locale`](crates/lunarlight-locale/README.md) · [`crypto`](crates/lunarlight-crypto/README.md) |
| engines | [`redact`](crates/lunarlight-redact/README.md) · [`webhook`](crates/lunarlight-webhook/README.md) · [`statement`](crates/lunarlight-statement/README.md) · [`messageformat`](crates/lunarlight-messageformat/README.md) · [`oauth`](crates/lunarlight-oauth/README.md) |
| edges | [`egress`](crates/lunarlight-egress/README.md) · [`store`](crates/lunarlight-store/README.md) · [`files`](crates/lunarlight-files/README.md) · [`pace`](crates/lunarlight-pace/README.md) |
| proof | [`testkit`](crates/lunarlight-testkit/README.md) · [`cassette`](crates/lunarlight-cassette/README.md) · [`doctor`](crates/lunarlight-doctor/README.md) |

[.docs/components.md](.docs/components.md) lists all of them, and which
language carries each.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Getting started

> **Status: before 0.1.** Nothing is published. [TODO.md](TODO.md) says
> what is built and what is being built.

The commands below are for once it is published. Until then, take a crate
from git, `cargo add lunarlight --git https://github.com/nightworksio/lunarlight`,
or by path from a clone, and build the rest from a clone as each page says.

- **Rust:** `cargo add lunarlight`, or one crate; [taking a few](.docs/components.md#everything-or-only-what-you-need).
- **PHP:** `pie install nightworksio/ext-lunarlight`, in [bindings/php](bindings/php/README.md).
- **TypeScript:** `npm install @nightworksio/lunarlight-redact`, in [bindings/wasm](bindings/wasm/README.md).
- **C, Swift, Kotlin:** the C ABI and `lunarlight.h`, in [bindings/c](bindings/c/README.md).
- **Python:** `pip install lunarlight-redact`, in [bindings/python](bindings/python/README.md).
- **Go:** `go get github.com/nightworksio/lunarlight-go`, in [packages/go](packages/go/README.md).
- **How each carries the engines:** [.docs/languages.md](.docs/languages.md).

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Documentation

- [.docs/](.docs/README.md): the index of every page.
- [SPEC.md](SPEC.md): the design, its layers and its rules.
- [vectors/README.md](vectors/README.md): the contract every
  implementation passes.
- [The ADRs](.docs/adr/README.md): why it is shaped this way.
- [The CI guide](.docs/guides/ci-baseline.md): the gate, for your own project.
- [The release train](.docs/guides/release-train.md): a release from the
  newest green commit, for your own project too.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) says how work lands; [AGENTS.md](AGENTS.md) holds the rules every change keeps.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Licence

**Source-available** under the [Hippocratic License 3.0](LICENSE.md), which is not an OSI licence; [NOTICE.md](NOTICE.md) says why.

<p align="center">
  <a href="https://lunarlight.build"><img alt="Lunarlight's mark, a crescent moon whose dark side is a frame of tiles, one of them lit" src=".docs/brand/lunarlight-mark.svg" width="32"></a>
  <br>
  <sub><a href="https://lunarlight.build">lunarlight.build</a> · a NightWorks.io project</sub>
</p>
