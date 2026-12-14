# lunarlight-moth-sql

Moth's SQL: hand-written SQL with typed parameters over postgres, sqlite,
Cloudflare D1 and Spin's SQLite, and versioned migrations, run by a
command or as an application starts.

No query is built for the application: what it asks is the SQL it wrote,
and what it binds is typed. A feature crate is a part an application may
leave out, so it names `moth` and the components and no other feature
crate, builds for both wasm32 targets, and reaches no runtime and no
driver; each host hands it its database. Its row in the architecture
table lists no outside crate.

The crate is empty: it is TODO's P10.18.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
