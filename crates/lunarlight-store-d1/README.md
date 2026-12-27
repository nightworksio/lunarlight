# lunarlight-store-d1

Layer 3, edges, runtime adapter: the SQL port over Cloudflare D1.

`D1` is a `Sql` over the binding a Worker has to its
database. It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
has the binding: anywhere else this crate is empty.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
