# lunarlight-store-postgres

Layer 3, edges, runtime adapter: the SQL port over Postgres, for native hosts.

`Postgres` is a `Sql` over one connection. This is where a runtime is
allowed: the connection is read on a task of tokio's. TLS is rustls, never
OpenSSL, so a static musl build keeps working, and which certificates it
accepts is `lunarlight-native`'s, which every native adapter shares.

Every wait of the database is a `Timeout`: `lunarlight_clock`'s, held
to the longest statement timeout Postgres holds by a type of its own, so
`Options` cannot be given one the server refuses at every login.

A standby is refused as each connection is made, as a
`Standby`, so a read is never one of a server that lags
behind the one written to. A server from 14 on says by itself what it is,
and an older one is asked once. A server that takes writes becomes no
standby under an open connection.

A database or a role whose transactions are read-only by default works as it
is set: its reads are not old, and its writes are refused by the server.

What stands between is not held. A pooler or a proxy that sends the reads
of a transaction to a standby by itself answers old ones, and is set not to
for a store that signs people in. So may one that keeps this connection open
as the server behind it becomes another, as after a failover: a connection
is asked once.

A standby that takes over has only the writes that reached it. Where
replication is asynchronous the last ones may be lost, a sign-out among
them, though they were answered.

One of no time, or past that, is refused as `lunarlight_clock`'s
`NoTimeout`, which `lunarlight-problem` explains with its `clock`
feature: this crate has no error of its own to explain, and a store's
are explained by `lunarlight-store`'s `problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
