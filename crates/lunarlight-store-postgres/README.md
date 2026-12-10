# lunarlight-store-postgres

Layer 3, edges, runtime adapter: the SQL port over Postgres, for native hosts.

`Postgres` is a `Sql` over one connection. This is where a runtime is
allowed: the connection is read on a task of tokio's. TLS is rustls, never
OpenSSL, so a static musl build keeps working, and which certificates it
accepts is `lunarlight-native`'s, which every native adapter shares.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
