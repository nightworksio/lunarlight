# lunarlight-store-d1

Layer 3, edges, runtime adapter: the SQL port over Cloudflare D1.

`D1` is a `Sql` over the binding a Worker has to its
database. It exists on `wasm32-unknown-unknown`, beside the JavaScript host that
has the binding: anywhere else this crate is empty.

Every transaction is run by the database's primary, so its reads are never
old. A session of D1's Sessions API may read a replica, and is refused.

## Where its suites run

The suites of every SQL database run over D1 inside workerd, under
Miniflare (`just workerd`), and in Node over a D1 made of Node's own
SQLite (`just node`), so a build with no workerd holds the binding to the
port too.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
