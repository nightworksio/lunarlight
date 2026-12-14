# lunarlight-moth-tokio

Moth on a native process: requests served by `hyper` over `tokio`,
egress through `egress-tokio`, the store in `store-postgres` or
`store-sqlite`, a queue as a table in the SQL store, and a timer for
scheduled jobs.

A host crate turns its own request into an `http` crate `Request`, and a
`Response` back into its own, and gives the application what its host
has. It is the one kind of Moth crate that names a runtime: its row in
the architecture table lists `http`, `hyper` and `tokio`. It names
`moth`, the feature crates whose ports it gives, and the kit's adapters
for its host.

The crate is empty: it is TODO's P10.4.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
