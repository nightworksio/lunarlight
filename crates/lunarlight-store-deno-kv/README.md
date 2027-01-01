# lunarlight-store-deno-kv

Layer 3, edges, runtime adapter: the key-value port over Deno KV.

`DenoKv` is a `Kv` over what `Deno.openKv()` answers.
It exists on `wasm32-unknown-unknown`, beside the Deno that has the store:
anywhere else this crate is empty.

A page of the keys under a prefix is a list Deno is asked to begin after the
cursor's key and to end one entry past the page, in Deno's own order: that of
the keys' parts, each compared byte by byte.

A batch of up to 100 writes is one atomic operation, a check and a set or a
delete for each, and the check alone for a key that was only read. Deno says
only that a check failed, so each key is read after to name the one that
moved.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
