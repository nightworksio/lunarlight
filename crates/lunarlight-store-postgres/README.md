# lunarlight-store-postgres

Layer 3, edges, runtime adapter: the SQL port over Postgres, for native hosts.

`Postgres` is a `Sql` over one connection. This is where a runtime is
allowed: the connection is read on a task of tokio's. TLS is rustls, never
OpenSSL, so a static musl build keeps working, and which certificates it
accepts is `lunarlight-native`'s, which every native adapter shares.

Every wait of the database is a `Timeout`: `lunarlight_clock`'s, held
to the longest statement timeout Postgres holds by a type of its own, so
`Options` cannot be given one the server refuses at every login.

One of no time, or past that, is refused as `lunarlight_clock`'s
`NoTimeout`, which `lunarlight-problem` explains with its `clock`
feature: this crate has no error of its own to explain, and a store's
are explained by `lunarlight-store`'s `problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
