---
section: reference
---

# The components

Each component is a crate of its own, in one of five layers. A component
depends only on components in a lower layer, and a test fails the build
when one does not. [SPEC.md](../SPEC.md) 2.2 says why, and the
[specification's pages](README.md#the-specification) describe each
component.

## By layer

| Layer | Components |
|---|---|
| base | `secret` · `withheld` · `clock` · `rand` · `lines` · `glob` · `port` · `shown` · `backoff` · `named` · `number` · `forges` · `ip` · `cbor` · `units` · `bytes` · `calendar` · `idna` · `encoding` · `unicode` · `lock` · `said` · `textmark` |
| values | `http` · `socket` · `problem` · `locale` · `xml` · `json` · `yaml` · `toml` · `sse` · `version` · `schedule` · `codegen` · `csv` · `ident` · `gitconfig` · `re2` · `tar` · `gzip` · `schema` · `typed` · `url` · `exposition` · `trace` (+ OTLP over gRPC from a native process) · `cloudevents` · `log` · `wrangler` · `vendors` · `merge` · `directive` · `settings` · `crypto` (+ three adapters) |
| engines | `slack` · `redact` · `openid` · `webhook` · `statement` · `messageformat` · `facts` · `markdown` · `aws` (+ Lambda's runtime API) · `feed` · `signature` · `oauth` · `codeowners` · `hls` · `ci` · `oci` · `sigstore` · `mail` · `gateway` · `forge` · `config` · `llm` · `token` · `webpush` · `ical` · `webauthn` · `session` · `registry` · `crawl` · `jsonld` · `translate` · `mcp` (+ a server on a program's own streams, over tokio) · `browser` · `prose` · `spa` · `client` · `shortcuts` (+ a page's DOM, and Leptos) · `parts` · `promql` · `contract` · `activitypub` · `catalog` · `chat` |
| edges | `egress` (+ reqwest, tokio connections, Workers fetch, Workers connections, Spin and Fastly adapters) · `pace` · `store` (+ an adapter per backend) · `cache` · `audit` · `files` (+ the host's file system) · `claim` (+ who lives on a machine) · `daemon` (+ the managers of a machine) · `queue` · `sql` · `ledger` · `workflow` · `mailer` · `signin` · `signin-mailer` · `tuf` · `webhook-sender` · `native` · `stop-tokio` · `apart` · `open` · `prompt` |
| proof | `testkit` · `cassette` · `doctor` |

Each crate's README, under `crates/lunarlight-<name>/`, is its crate doc:
what it does, what it refuses, and how to take it.

## In PHP and TypeScript

Which language carries each component. [languages.md](languages.md) says
how the extension, the module and the packages carry them.

| Component | PHP | TypeScript |
|---|---|---|
| `redact` · `openid` · `webhook` · `statement` · `token` | extension | package, module |
| `webauthn` · `session` | | package, module |
| `webpush` · `toml` · `activitypub` · `gateway` · `mail` · `oauth` | extension | package |
| `locale` · `messageformat` · `secret` · `clock` · `cbor` · `named` · `shown` · `backoff` · `glob` · `ip` · `units` · `json` · `sse` · `problem` · `csv` · `yaml` · `schedule` · `codegen` · `crypto` · `crypto-rustcrypto` · `crawl` · `jsonld` · `http` · `ident` · `trace` · `socket` · `merge` · `prose` · `cloudevents` · `cassette` · `doctor` · `ical` · `config` · `ci` | extension | package |
| `codeowners` · `egress` · `egress-tokio` (its WebSocket) | extension | |
| `forge` (+ its six families of calls) · `said` · `textmark` · `version` · `lines` · `pace` · `calendar` · `schema` · `url` · `idna` · `hls` · `mcp` · `browser` · `shortcuts` · `parts` · `xml` (its HTML reader) · `bytes` · `unicode` · `encoding` | | package |

No other component has a PHP class or a TypeScript package. What the
TypeScript packages share is a package of its own,
`@nightworksio/lunarlight-shared`, which they bring along.
[SPEC.md](../SPEC.md) 2.3 says why each row is as it is.

## Everything, or only what you need

Each component can be taken alone. For all of them at once, depend on
`lunarlight`: it re-exports every component under its short name
(`lunarlight::redact`, `lunarlight::http`), all on by default.

For a few, name them, or a whole layer:

```toml
# two components
lunarlight = { version = "…", default-features = false, features = ["redact", "webhook"] }
# or a layer
# lunarlight = { version = "…", default-features = false, features = ["engines"] }
```

A component's feature brings its crate without the parts that crate makes
optional. Each part is a feature beside it, as `webhook-sign` is beside
`webhook`, so the first line above verifies a webhook and signs none.

A release attaches `ext-lunarlight` and the WebAssembly module with every
component they carry. To build a smaller one, name its components or a
layer; each command prints where it wrote the result:

```bash
just ext redact,webhook
just wasm redact
```

A TypeScript package whose component is not in the module it finds
answers with its own code. A build of the extension without a component
registers none of its classes.
