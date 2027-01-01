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
  <a href="#licence"><img alt="Licence: MIT or Apache 2.0" src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue"></a>
  <a href="Cargo.toml"><img alt="MSRV" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fnightworksio%2Flunarlight%2Fmain%2FCargo.toml&amp;query=%24.workspace.package%5B'rust-version'%5D&amp;label=MSRV"></a>
</p>

Lunarlight is a set of independent components for the parts every
application ends up writing and few get right: secrets, webhooks,
outbound requests, formats, translations, bank statements and more. Take
one, a few or all of them.

The engines are written once, in Rust. PHP, TypeScript, Python, Go, Swift,
Java and Kotlin reach the same engines, or a twin held to the same answers
by shared test vectors.

[NightWorks](https://nightworks.io) keeps it, for its own projects first and
then for anyone who wants one of these pieces without a framework.

The code is written with AI, under its owner's direction. NightWorks' own
applications are built on it.

It is tested by the line and by the mutant: in every language but Swift, CI
fails on a line no test runs, and on a fault put into the code that no test
notices. Nobody outside the project has audited it. [Stability](.docs/stability.md) says what is tested
where, what never was, and what a 0.x version promises.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Why Lunarlight

- **Nothing prints a secret.** A type that holds a credential redacts its
  `Debug` and `Display`, and serialising it needs an explicit `expose`.
- **One answer in every language.** Shared [test vectors](vectors/README.md)
  hold each language to the same answers, for the components it carries.
- **No runtime in the core.** Every core crate builds for `wasm32`, so
  the same code runs natively, in Workers and in Spin.
- **Take one, a few or all.** Each component stands alone in a layer, and
  nothing is set up at startup.
- **Bounded and explained.** Every reader has limits, and every error
  says what happened, what it means and what to do, never the input.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> What it does

| Area | Components | Page |
|---|---|---|
| Secrets | `secret` · `withheld` · `settings` · `redact` · `shown` · `prompt` | [secrets](.docs/components/secrets.md) |
| Webhooks and events | `webhook` · `openid` · `cloudevents` · `signature` | [webhooks](.docs/components/webhooks.md) |
| Crypto | `crypto` · `token` · `webauthn` · `session` · `webpush` · `sigstore` · `tuf` | [crypto](.docs/components/crypto.md) |
| HTTP | `http` · `url` · `ip` · `idna` · `places` · `sse` · `socket` | [http](.docs/components/http.md) |
| Outbound | `egress` · `pace` · `native` | [egress](.docs/components/egress.md) |
| Time | `clock` · `rand` · `port` · `backoff` · `lock` · `calendar` · `schedule` · `ical` | [time](.docs/components/time.md) |
| Formats | `json` · `yaml` · `toml` · `wrangler` · `xml` · `csv` · `config` · `gitconfig` · `tar` · `gzip` · `schema` · `typed` · `codegen` · `cbor` · `units` · `number` · `bytes` · `encoding` | [formats](.docs/components/formats.md) |
| Text | `locale` · `said` · `textmark` · `messageformat` · `catalog` · `markdown` · `prose` · `lines` · `merge` · `glob` · `re2` · `named` · `unicode` | [text](.docs/components/text.md) |
| Money | `statement` · `ident` | [money](.docs/components/money.md) |
| The web | `feed` · `crawl` · `jsonld` · `hls` · `activitypub` · `browser` · `open` | [web](.docs/components/web.md) |
| Apps in the browser | `spa` · `client` · `contract` | [apps](.docs/components/apps.md) |
| A page in a browser | `shortcuts` · `parts` · `dom` · `leptos` | [page](.docs/components/page.md) |
| Services | `oauth` · `aws` · `llm` · `mail` · `chat` · `slack` · `gateway` · `mcp` · `mcp-tokio` · `forge` · `forges` · `registry` · `oci` · `translate` · `vendors` | [services](.docs/components/services.md) |
| State | `store` · `cache` · `audit` · `sql` · `files` · `claim`, with a backend per database | [storage](.docs/components/storage.md) |
| Work in the background | `queue` · `ledger` · `workflow` · `mailer` · `signin` · `signin-mailer` · `webhook-sender` · `daemon` · `stop-tokio` | [work](.docs/components/work.md) |
| Code | `facts` · `directive` · `codeowners` · `ci` · `version` · `check` | [code](.docs/components/code.md) |
| Errors and traces | `problem` · `doctor` · `trace` · `trace-grpc` · `log` · `exposition` · `promql` | [observing](.docs/components/observing.md) |
| Testing | `testkit` · `cassette` | [testing](.docs/components/testing.md) |

[Moth](.docs/moth/README.md) is a framework built from them: one
application on tokio, Cloudflare Workers, Spin, Fastly, AWS Lambda or Azure
Functions.
Nobody has to take it.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Install

| Language | Install | Page |
|---|---|---|
| Rust | `cargo add lunarlight-<name>`, or `lunarlight` with features | [Rust](.docs/start/rust.md) |
| PHP | `pie install nightworksio/ext-lunarlight`, then `composer require nightworksio/lunarlight` | [PHP](.docs/start/php.md) |
| TypeScript | `npm install @nightworksio/lunarlight-<name>` | [TypeScript](.docs/start/typescript.md) |
| WebAssembly | `npm install @nightworksio/lunarlight-wasm` | [others](.docs/start/other-languages.md#webassembly) |
| Python | `pip install lunarlight-<name>` | [others](.docs/start/other-languages.md#python) |
| Go | `go get github.com/nightworksio/lunarlight-go` | [others](.docs/start/other-languages.md#go) |
| Swift | `https://github.com/nightworksio/lunarlight-swift`, by SwiftPM | [others](.docs/start/other-languages.md#swift) |
| Java, Kotlin, Android | `io.nightworks.lunarlight:lunarlight-<name>` | [others](.docs/start/other-languages.md#java-kotlin-and-android) |
| C | from a clone, `just c native` | [others](.docs/start/other-languages.md#c) |

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Every language, one version

Every package has the same version, whatever its language. How far each
language is differs:

| Language | Components | How far |
|---|---|---|
| Rust | 124 | complete: the engines themselves |
| PHP | 46 | complete: every component planned for PHP, in one extension |
| TypeScript | 65 | complete: every component planned for TypeScript, a package each |
| Python | 19 | early |
| Go | 19 | early |
| Swift | 16 | early |
| Java, Kotlin, Android | 16 | early |
| C | 19 | the ABI that Go, Swift and the JVM are built on, as a library and a header you build |
| WIT | 18 | the same engines as one WebAssembly component, which you build |

Early means fewer components, and an API more likely to change. What is
there answers the same vectors.
[Which language carries what](.docs/components.md#in-php-and-typescript).

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> A taste

A line that holds a credential is cleaned before it is written, in Rust:

```sh
cargo add lunarlight --no-default-features --features redact,secret
```

<!-- from: crates/lunarlight/src/lib.rs -->

```rust
use lunarlight::redact::{Redactor, RuleError};
use lunarlight::secret::Secret;

fn main() -> Result<(), RuleError> {
    let password = Secret::named("DATABASE_PASSWORD", "hunter2");
    let redactor = Redactor::builder()
        .known(vec![password])
        .named_known(true)
        .build()?;

    // login failed for [REDACTED:DATABASE_PASSWORD]
    let line = redactor.text("login failed for hunter2");
    println!("{line}");
    Ok(())
}
```

And so is every record of a Monolog logger, in PHP:

```sh
pie install nightworksio/ext-lunarlight
composer require nightworksio/lunarlight monolog/monolog
```

<!-- from: packages/php/lunarlight/examples/log.php -->

```php
<?php

declare(strict_types=1);

use Lunarlight\Redact\Monolog\RedactingProcessor;
use Monolog\Handler\StreamHandler;
use Monolog\Logger;

require __DIR__ . '/../vendor/autoload.php';

$logger = new Logger('app', [new StreamHandler('php://output')], [new RedactingProcessor()]);

$logger->error('password=hunter2', ['token' => 'abc', 'user' => 7]);
```

The line reads `app.ERROR: password=[REDACTED] {"token":"[REDACTED]","user":7} []`,
after its time.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Documentation

- [.docs/](.docs/README.md): the index, with every component by layer.
- [.docs/components/](.docs/components/README.md): how to use each
  component, with examples in each language.
- [.docs/moth/](.docs/moth/README.md): the Moth framework.
- [.docs/stability.md](.docs/stability.md): versions, platforms, and how each
  is tested.
- [SPEC.md](SPEC.md): the design, its layers and its rules.
- [The ADRs](.docs/adr/README.md): why it is shaped this way.
- [The CI guide](.docs/guides/ci-baseline.md) and
  [the release train](.docs/guides/release-train.md): the gate and the
  release, for your own project too.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) says how work lands; [AGENTS.md](AGENTS.md) holds the rules every change keeps.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Licence

**Open source** under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you choose. [ETHICS.md](ETHICS.md) says what we ask of whoever uses the code: it is a request, and no part of either licence.

<p align="center">
  <a href="https://lunarlight.build"><img alt="Lunarlight's mark, a crescent moon whose dark side is a frame of tiles, one of them lit" src=".docs/brand/lunarlight-mark.svg" width="32"></a>
  <br>
  <sub><a href="https://lunarlight.build">lunarlight.build</a> · a NightWorks.io project</sub>
</p>
