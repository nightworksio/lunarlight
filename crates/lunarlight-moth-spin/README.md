# lunarlight-moth-spin

Moth on Spin: requests through `spin-sdk`'s wasi-http, egress through
`egress-spin`, the store in `store-spin`, Spin's SQLite, and its cron
trigger, by which a scheduled job polls a table where a queue would be.

A host crate turns its own request into an `http` crate `Request`, and a
`Response` back into its own, and gives the application what its host
has. Its row in the architecture table lists `http` and `spin-sdk`, and
it is built for `wasm32-wasip2`, where a Spin component runs. Spin's
values are not `Send`, so it wraps them as `egress-spin` does. It names
`moth`, the feature crates whose ports it gives, and the kit's adapters
for its host.

The crate is empty: it is TODO's P10.6.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
