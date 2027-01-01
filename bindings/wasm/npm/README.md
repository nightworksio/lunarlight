# @nightworksio/lunarlight-wasm

Lunarlight's engines as one WebAssembly module, built from the Rust crates:
`redact`, `webhook`, `statement`, `webauthn`, `token` and `session`.

```sh
npm install @nightworksio/lunarlight-wasm
```

The package of each component answers with its own TypeScript, and the same
with this module, sooner. Hand it the module once:

```ts
import { useWasm } from '@nightworksio/lunarlight-redact';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used
```

Importing it starts it: from the disk in Node 22 or later, as a module the
bundler uploads in Cloudflare Workers, and by a fetch in a browser. Keep it at
the version of the packages that use it; a module of another version is
refused, and the package answers with its own code.

A Worker that wants fewer engines builds its own module of those it uses:
see [the binding](https://github.com/nightworksio/lunarlight/tree/main/bindings/wasm#readme).

`SHA256SUMS` names each file the package holds, and `NOTICE-THIRD-PARTY.txt`
the crates in the module with their licences. Licensed under MIT or Apache 2.0,
as you choose.
