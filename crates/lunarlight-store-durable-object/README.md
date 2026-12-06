# lunarlight-store-durable-object

Layer 3, edges, runtime adapter: the SQL port over the storage of a Cloudflare
Durable Object.

`DurableObject` is a `Sql` over the SQLite database
an object has to itself, for the code that runs in the object. It exists on
`wasm32-unknown-unknown`, beside the JavaScript host that has the storage:
anywhere else this crate is empty.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
