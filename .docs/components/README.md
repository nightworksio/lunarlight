# Using the components

A page per area, each with what a component is for, a short example in
every language it ships in, its key types, its limits and errors, and
links to its spec and vectors.

Every example is code that runs: a Rust doctest or example, or a slice
of a PHP or TypeScript test. The marker above each names its file, and
`.github/scripts/docs.py` fails the build where the example is no longer
in it.

| Page | Components |
|---|---|
| [Secrets and redaction](secrets.md) | `secret` · `withheld` · `settings` · `redact` · `shown` · `prompt` |
| [Keys, tokens, passkeys and push](crypto.md) | `crypto` and its adapters · `token` · `webauthn` · `session` · `webpush` · `sigstore` · `tuf` |
| [Webhooks, events and signed messages](webhooks.md) | `webhook` · `openid` · `cloudevents` · `signature` |
| [HTTP, URLs and addresses](http.md) | `http` · `url` · `ip` · `idna` · `places` · `sse` · `socket` |
| [Outbound requests](egress.md) | `egress` and its adapters · `pace` · `native` |
| [Time, chance and waiting](time.md) | `clock` · `rand` · `port` · `backoff` · `lock` · `calendar` · `schedule` · `ical` |
| [Formats](formats.md) | `json` · `yaml` · `toml` · `wrangler` · `xml` · `csv` · `config` · `gitconfig` · `tar` · `gzip` · `schema` · `typed` · `codegen` · `cbor` · `units` · `number` · `bytes` · `encoding` |
| [Languages, messages and text](text.md) | `locale` · `said` · `textmark` · `messageformat` · `catalog` · `markdown` · `prose` · `lines` · `merge` · `glob` · `re2` · `named` · `unicode` |
| [Bank statements and identifiers](money.md) | `statement` · `ident` |
| [Reading the web](web.md) | `feed` · `crawl` · `jsonld` · `hls` · `activitypub` · `browser` · `open` |
| [Apps in the browser](apps.md) | `spa` · `client` · `contract` |
| [A page in a browser](page.md) | `shortcuts` · `parts` · `dom` · `leptos` |
| [Talking to services](services.md) | `oauth` · `aws` · `aws-lambda` · `llm` · `mail` · `chat` · `slack` · `gateway` · `mcp` · `mcp-tokio` · `forge` · `forges` · `registry` · `oci` · `ask` · `translate` · `vendors` |
| [Keeping state](storage.md) | `store` and its backends · `cache` · `audit` · `sql` · `files` and its backends · `claim` |
| [Work in the background](work.md) | `queue` · `ledger` · `workflow` · `mailer` · `signin` · `signin-mailer` · `webhook-sender` · `daemon` · `stop-tokio` |
| [Code and repositories](code.md) | `facts` · `directive` · `codeowners` · `ci` · `version` · `check` |
| [Errors, health and traces](observing.md) | `problem` · `doctor` · `trace` · `trace-grpc` · `log` · `exposition` · `promql` |
| [Testing](testing.md) | `testkit` · `cassette` · the vectors |

[components.md](../components.md) lists every component by layer, and
which language carries each. To start in one language, see
[Rust](../start/rust.md), [PHP](../start/php.md),
[TypeScript](../start/typescript.md) or
[the others](../start/other-languages.md).
