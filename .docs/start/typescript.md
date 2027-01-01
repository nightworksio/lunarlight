# Lunarlight in TypeScript

Each component with a twin is a package, `@nightworksio/lunarlight-<name>`,
with the crate's API and the crate's answers.

They are ES modules alone, with no CommonJS build, and need Node 24 or
later. They use no Node built-in, so they also run in a browser and in a
Cloudflare Worker.

## Install

```sh
npm install @nightworksio/lunarlight-redact @nightworksio/lunarlight-secret
```

## A first module

It knows a password, and takes it out of a line before the line is
written:

<!-- from: packages/ts/redact/test/first.ts -->

```ts
import { Redactor } from '@nightworksio/lunarlight-redact';
import { Secret } from '@nightworksio/lunarlight-secret';

const password = Secret.named('DATABASE_PASSWORD', 'hunter2');
const redactor = new Redactor({ known: [password], namedKnown: true });

/** A line as it may be written to a log. */
export function cleaned(line: string): string {
    // 'login failed for hunter2' is 'login failed for [REDACTED:DATABASE_PASSWORD]'
    return redactor.text(line);
}
```

Every other rule that ships is on beside it: credentials by the key they are
under, and by their shape.

[Verifying a webhook](../../packages/ts/webhook/README.md) takes a package
more, `@nightworksio/lunarlight-webhook`, and runs on WebCrypto.

## The package, or the module

`redact`, `webhook`, `openid` and `statement` are engines the WebAssembly
module `@nightworksio/lunarlight-wasm` carries too. Each package answers
with its own TypeScript, and with `useWasm` hands its work to the module
where one is loaded that carries its component at the package's version.
Both give the same answers; the module is faster, the package smaller.

Every other package is TypeScript alone, as crossing into the module
would cost more than the work. [languages.md](../languages.md) says
which carries what, and
[bindings/wasm](../../bindings/wasm/README.md) how the module is built
and sized.

## What has a package

- Secrets and crypto: `secret`, `redact`, `shown`, `crypto`, `token`,
  `webauthn`, `session`, `webpush`.
- Webhooks and HTTP: `webhook`, `openid`, `cloudevents`, `http`, `url`,
  `idna`, `ip`, `sse`, `socket`, `oauth`.
- Formats: `json`, `yaml`, `toml`, `csv`, `cbor`, `schema`, `codegen`,
  `config`, `units`, `bytes`, `encoding`, and the HTML reader of `xml`.
- Text: `locale`, `said`, `textmark`, `messageformat`, `prose`, `lines`,
  `merge`, `glob`, `named`, `unicode`.
- Time: `clock`, `backoff`, `pace`, `calendar`, `schedule`, `ical`.
- Data and the web: `statement`, `ident`, `crawl`, `jsonld`, `hls`,
  `activitypub`, `browser`.
- A page in a browser: `shortcuts`, `parts`.
- Services and tools: `mail`, `gateway`, `mcp`, `forge`, `ci`,
  `version`, `problem`, `trace`, `doctor`, `cassette`.

Each [component page](../components/README.md) shows its TypeScript
beside its Rust.
