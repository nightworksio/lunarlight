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

Lunarlight is a set of components for the parts every application ends up
writing and few get right: secrets that cannot be printed, redaction, safe
egress, problem details, webhook signatures, bank statements, translated
messages, stores, source-code facts, fakes, recorded fixtures and doctor
reports.

Take one component, or a few, or all of them. Each stands on its own, nothing
is set up at startup, and none decides how your application is shaped. Every
core crate builds for `wasm32`, so the same code runs natively, in Workers and
in Spin.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> The components

| Layer | Components |
|---|---|
| base | `secret` · `clock` · `rand` · `lines` · `glob` · `port` · `shown` · `backoff` · `named` · `ip` · `cbor` · `units` · `slack` · `bytes` · `calendar` · `idna` |
| values | `http` · `socket` · `problem` · `locale` · `xml` · `json` · `yaml` · `sse` · `version` · `schedule` · `codegen` · `csv` · `ident` · `gitconfig` · `schema` · `url` · `crypto` (+ three adapters) |
| engines | `redact` · `webhook` · `statement` · `messageformat` · `facts` · `markdown` · `aws` (+ Lambda's runtime API) · `feed` · `signature` · `oauth` · `codeowners` · `hls` · `ci` · `oci` · `mail` · `gateway` · `forge` · `config` · `llm` · `token` · `webpush` · `ical` · `webauthn` · `registry` · `crawl` · `jsonld` |
| edges | `egress` (+ reqwest, tokio connections, Workers fetch, Workers connections, Spin and Fastly adapters) · `pace` · `store` (+ an adapter per backend) · `files` (+ the host's file system) · `activitypub` · `chat` |
| proof | `testkit` · `cassette` · `doctor` |

A component depends only on components in a lower layer, and a test fails
the build when one does not.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> In PHP and TypeScript

The Rust crate is the engine. PHP gets one extension, `ext-lunarlight`,
whose classes are the API, and TypeScript and Workers get one WebAssembly
module, `@nightworksio/lunarlight-wasm`, each carrying every component it
holds by default. Beside the extension is one Composer package,
`nightworksio/lunarlight`, which requires it at its own version and
declares its classes for an analysis and an editor; beside the module is
an npm package per component, with the same API. Any other language that
calls C, a mobile plugin's Swift or Kotlin among them, gets `lunarlight-c`:
the engines as a C ABI with its header, `lunarlight.h`, and a secret as a
handle beside them. Python gets `lunarlight-native`, one extension of the
engines, and over it a typed package per component, `lunarlight-redact`,
`lunarlight-webhook`, `lunarlight-statement`, `lunarlight-messageformat`
and `lunarlight-locale`, with `lunarlight-secret`, a secret of Python's own
that nothing prints. Go gets one module,
`github.com/nightworksio/lunarlight-go`, with a package per component the C
ABI carries, over its WebAssembly build, which the module embeds and wazero
runs, so it builds without cgo on every platform Go does, and a `secret`
package of Go's own.

In PHP the extension is the one implementation, and a host that cannot
load it, as shared hosting or NativePHP, is not served. A TypeScript
package hands its work to the module wherever one is loaded that carries
its component at the package's own version. Where none is, as in a Worker
that cannot afford the module's size, the package answers with its own
TypeScript, and its vectors run a second time through the module, inside a
count of the calls into it, so a package that does not hand its work over
fails. Every implementation runs the same test vectors and gives the same
answers. Code
of your own, in any language, can be held to the same answers without taking a
package: [vectors/README.md](vectors/README.md) is the contract.

| Component | PHP | TypeScript |
|---|---|---|
| `redact` · `webhook` · `statement` | extension | package, module |
| `locale` · `messageformat` · `secret` · `clock` · `cbor` · `named` · `shown` · `backoff` · `glob` · `ip` · `units` · `json` · `sse` · `problem` · `csv` · `yaml` · `schedule` · `codegen` · `crypto` · `crawl` · `jsonld` | extension | package |
| `activitypub` · `cassette` · `config` · `doctor` · `forge` (+ its six families of calls) · `gateway` · `mail` · `oauth` · `crypto`'s adapter · `http` · `token` · `ident` · `webauthn` · `ical` · `webpush` · `version` · `ci` · `lines` · `pace` · `calendar` · `schema` · `url` | | package |

Every other component is Rust only, `bytes` aside, which the packages share.
[SPEC.md](SPEC.md) 2.3 says why each row is as it is.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Everything, or only what you need

Each component is a crate of its own and can be taken alone. For all of them
at once, depend on `lunarlight`: it re-exports every component under its
short name (`lunarlight::redact`, `lunarlight::http`), all on by default. For
a few, name them, or a whole layer:

```toml
# two components
lunarlight = { version = "…", default-features = false, features = ["redact", "webhook"] }
# or a layer
# lunarlight = { version = "…", default-features = false, features = ["engines"] }
```

A release attaches `ext-lunarlight` and the WebAssembly module with every
component they carry. To build a smaller one, name its components or a
layer; each command prints where it wrote the result:

```bash
just ext redact,webhook
just wasm redact
```

A TypeScript package whose component is not in the module it finds answers
with its own code. A build of the extension without a component registers
none of its classes.

> **Status: before 0.1.** Nothing is published. [SPEC.md](SPEC.md) is the
> design, and [TODO.md](TODO.md) says what is built and what is being built.

## <picture><source media="(prefers-color-scheme: dark)" srcset=".docs/brand/heading-dark.svg"><img alt="" src=".docs/brand/heading-light.svg" width="18" height="18"></picture> Licence

Lunarlight is **source-available** under the
[Hippocratic License 3.0](LICENSE.md). You may read, run and modify it, and the
licence adds ethical-use clauses on top. It is not open source in the OSI
sense; [NOTICE.md](NOTICE.md) explains why.

<p align="center">
  <a href="https://lunarlight.build"><img alt="Lunarlight's mark, a crescent moon whose dark side is a frame of tiles, one of them lit" src=".docs/brand/lunarlight-mark.svg" width="32"></a>
  <br>
  <sub><a href="https://lunarlight.build">lunarlight.build</a> · a NightWorks.io project</sub>
</p>
