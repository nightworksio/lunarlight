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
outbound requests, formats, translations, bank statements and more.

The engines are Rust. The same engines answer in PHP, TypeScript,
WebAssembly, C, Python, Go, Swift, Java and Kotlin, held to one answer by
shared test vectors.

> **Status: before 0.1.** Nothing is published yet: take the crates from
> git and build the rest from a clone, as each language's page says.
> [TODO.md](TODO.md) says what is built and what is being built.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Why Lunarlight

- **Nothing prints a secret.** A type that holds a credential redacts its
  `Debug` and `Display`, and serialising it needs an explicit `expose`.
- **One answer in every language.** Shared [test vectors](vectors/README.md)
  hold Rust, PHP, TypeScript and the rest to the same answers.
- **No runtime in the core.** Every core crate builds for `wasm32`, so
  the same code runs natively, in Workers and in Spin.
- **Take one, a few or all.** Each component stands alone in a layer, and
  nothing is set up at startup.
- **Bounded and explained.** Every reader has limits, and every error
  says what happened, what it means and what to do, never the input.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> What it does

| Area | Components | Page |
|---|---|---|
| Secrets | `secret` · `withheld` · `settings` · `redact` · `shown` | [secrets](.docs/components/secrets.md) |
| Webhooks and events | `webhook` · `openid` · `cloudevents` · `signature` | [webhooks](.docs/components/webhooks.md) |
| Crypto | `crypto` · `token` · `webauthn` · `session` · `webpush` · `sigstore` · `tuf` | [crypto](.docs/components/crypto.md) |
| HTTP | `http` · `url` · `ip` · `idna` · `places` · `sse` · `socket` | [http](.docs/components/http.md) |
| Outbound | `egress` · `pace` | [egress](.docs/components/egress.md) |
| Time | `clock` · `rand` · `backoff` · `lock` · `calendar` · `schedule` · `ical` | [time](.docs/components/time.md) |
| Formats | `json` · `yaml` · `toml` · `wrangler` · `xml` · `csv` · `config` · `schema` · `typed` · `codegen` · `cbor` · `units` · `number` · `encoding` | [formats](.docs/components/formats.md) |
| Text | `locale` · `said` · `textmark` · `messageformat` · `catalog` · `markdown` · `prose` · `lines` · `merge` · `glob` · `re2` · `named` · `unicode` | [text](.docs/components/text.md) |
| Money | `statement` · `ident` | [money](.docs/components/money.md) |
| The web | `feed` · `crawl` · `jsonld` · `hls` · `activitypub` · `browser` | [web](.docs/components/web.md) |
| Apps in the browser | `spa` · `client` · `contract` | [apps](.docs/components/apps.md) |
| A page in a browser | `shortcuts` · `parts` · `dom` · `leptos` | [page](.docs/components/page.md) |
| Services | `oauth` · `aws` · `llm` · `mail` · `chat` · `gateway` · `mcp` · `forge` · `registry` · `oci` · `translate` | [services](.docs/components/services.md) |
| State | `store` · `cache` · `audit` · `files`, with a backend per database | [storage](.docs/components/storage.md) |
| Code | `facts` · `directive` · `codeowners` · `ci` · `version` · `check` | [code](.docs/components/code.md) |
| Errors and traces | `problem` · `doctor` · `trace` · `log` · `exposition` · `promql` | [observing](.docs/components/observing.md) |
| Testing | `testkit` · `cassette` | [testing](.docs/components/testing.md) |

[Moth](.docs/moth/README.md) is a framework built from them: one
application on tokio, Cloudflare Workers, Spin, Fastly or AWS Lambda.
Nobody has to take it.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Install

From 0.1.0 every release puts each package on its language's registry
([publishing](.docs/guides/publishing.md)). Until then, take Rust from git
and build the rest from a clone.

| Language | From source | Once 0.1.0 is published | Page |
|---|---|---|---|
| Rust | a git dependency, below | `cargo add lunarlight-<name>`, or `lunarlight` with features | [Rust](.docs/start/rust.md) |
| PHP | `just ext`, then load the library it prints | `pie install nightworksio/ext-lunarlight`, `composer require nightworksio/lunarlight` | [PHP](.docs/start/php.md) |
| TypeScript | `just ts types`, then depend by path | `npm install @nightworksio/lunarlight-<name>` | [TypeScript](.docs/start/typescript.md) |
| WebAssembly | `just wasm <components>` | `lunarlight-wasm-<tag>.tar.gz` on each GitHub release | [others](.docs/start/other-languages.md#webassembly) |
| C, Kotlin | `just c native`, with `lunarlight.h` | built from source as well | [others](.docs/start/other-languages.md#c-and-kotlin) |
| Python | `just python` | `pip install lunarlight-<name>`, over `lunarlight-native` | [others](.docs/start/other-languages.md#python) |
| Go | `just go wasm` | `go get github.com/nightworksio/lunarlight-go` | [others](.docs/start/other-languages.md#go) |
| Swift | `just swift engine`, then depend by path | `.package(url: "https://github.com/nightworksio/lunarlight-swift", from: "0.1.0")` | [others](.docs/start/other-languages.md#swift) |
| Java, Kotlin, Android | `just jvm`, then depend on the repository it writes | `io.nightworks.lunarlight:lunarlight-<component>` | [others](.docs/start/other-languages.md#java-kotlin-and-android) |

In Rust, from git:

```toml
[dependencies]
lunarlight = { git = "https://github.com/nightworksio/lunarlight", default-features = false, features = ["redact"] }
```

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> A taste

A line that holds a credential is cleaned before it is written, in Rust:

<!-- from: crates/lunarlight-redact/src/lib.rs -->

```rust
let redactor = Redactor::builder()
    .known(vec![Secret::named("DATABASE_PASSWORD", "hunter2")])
    .named_known(true)
    .build()?;

// By value, under the name it was learned by, and by key.
let line = redactor.text("login failed for hunter2");
assert_eq!(line, "login failed for [REDACTED:DATABASE_PASSWORD]");
let line = redactor.text("GET /export?api_key=k-7f3a&page=2");
assert_eq!(line, "GET /export?api_key=[REDACTED]&page=2");
```

And every Monolog record is cleaned the same way, in PHP:

<!-- from: packages/php/lunarlight/tests/Redact/LoggingTest.php -->

```php
$handler = new TestHandler();
$redactor = new Redactor(new Rules(marker: '<gone>', known: ['token' => 'opensesame']));
new Logger('app', [$handler], [new RedactingProcessor($redactor)])->info('it is opensesame');

self::assertSame('it is <gone>', $handler->getRecords()[0]->message);
```

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Documentation

- [.docs/](.docs/README.md): the index, with every component by layer.
- [.docs/components/](.docs/components/README.md): how to use each
  component, with examples in each language.
- [.docs/moth/](.docs/moth/README.md): the Moth framework.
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
