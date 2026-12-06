# lunarlight-store-sqlite

Layer 3, edges, runtime adapter: the SQL port over SQLite, for native hosts.

`Sqlite` is a `Sql` over one file, or over memory. SQLite itself is built
in, so nothing has to be installed and every machine has the same one. It
waits by blocking a thread, so each transaction runs on one of tokio's
blocking threads: this is where a runtime is allowed.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
