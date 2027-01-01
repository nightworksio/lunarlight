# Lunarlight in TypeScript

Each component with a twin is a package, `@nightworksio/lunarlight-<name>`,
with the crate's API and the crate's answers. They are ES modules, and
run in Node, in a browser and in a Cloudflare Worker.

## Install

Nothing is published yet. Until 0.1.0, build them from a clone, which
writes each package's `dist/`, and depend on the package's directory by
path:

```sh
pnpm --dir packages/ts install --frozen-lockfile
pnpm --dir packages/ts run types
```

Once 0.1.0 is released, they come from npm:

```sh
npm install @nightworksio/lunarlight-redact @nightworksio/lunarlight-webhook
```

## A first module

A redactor, with every rule that ships on unless the options replace it:

<!-- from: packages/ts/redact/test/redactor.test.ts -->

```ts
const text = joined('Authorization: Bearer ab<>c, db://u:p@h');
expect(standard.text(text)).toBe('Authorization: [REDACTED] db://[REDACTED]@h');
```

A webhook's delivery verified on WebCrypto, from the headers a runtime
hands over:

<!-- from: packages/ts/webhook/test/verify.test.ts -->

```ts
const headers = new Headers({ 'x-sig': await signature(body) });
expect(await verify(github, await delivery({ headers }))).toEqual({
    scheme: 'X-Sig',
    proof: 'signed',
    id: expect.stringMatching(/^X-Sig:[0-9a-f]{64}$/) as string,
    until: null,
    key: null,
    // The SHA-256 of the body.
    digest: '037c9214eef74cc3887f3a4f085b4e17d76280dafd273b0ee160c09c4ba1cfd4',
});
```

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
  `ip`, `sse`, `socket`, `oauth`.
- Formats: `json`, `yaml`, `toml`, `csv`, `cbor`, `schema`, `codegen`,
  `config`, `units`, `bytes`.
- Text: `locale`, `textmark`, `messageformat`, `prose`, `lines`, `merge`, `glob`, `named`.
- Time: `clock`, `backoff`, `pace`, `calendar`, `schedule`, `ical`.
- Data and the web: `statement`, `ident`, `crawl`, `jsonld`, `hls`,
  `activitypub`, `browser`.
- A page in a browser: `shortcuts`, `parts`.
- Services and tools: `mail`, `gateway`, `mcp`, `forge`, `ci`,
  `version`, `problem`, `trace`, `doctor`, `cassette`.

Each [component page](../components/README.md) shows its TypeScript
beside its Rust.
