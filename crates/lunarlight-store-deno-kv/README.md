# lunarlight-store-deno-kv

Layer 3, edges, runtime adapter: the key-value port over Deno KV.

`DenoKv` is a `Kv` over what `Deno.openKv()` answers.
It exists on `wasm32-unknown-unknown`, beside the Deno that has the store:
anywhere else this crate is empty.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
