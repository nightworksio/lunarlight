# lunarlight-store-durable-object

Layer 3, edges, runtime adapter: the SQL port over the storage of a Cloudflare
Durable Object, in the object and from a Worker.

`DurableObject` is a `Sql` over the SQLite
database an object has to itself, for the code that runs in the object.

`Reached` is one over the same database, for a Worker: each transaction
makes a stub of the object and calls a method of its class, `METHOD`
unless the Worker names another, which hands what it was given to
`DurableObject::answer`.

The object runs the statements in its storage, all or none, and what it
answers, or why it did not, crosses back as it would have been answered
in the object.

Each exists on `wasm32-unknown-unknown`, beside the JavaScript host that
has the storage and the binding: anywhere else this crate is empty.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
