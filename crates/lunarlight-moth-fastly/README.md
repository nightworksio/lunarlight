# lunarlight-moth-fastly

Moth on Fastly Compute: requests through `fastly`, and the store in
`store-fastly-kv`.

Fastly Compute has no SQL database, no queue and no scheduled job, so an
application that asks for one fails to build here, by a port this host
does not give, and not at its first message. A host crate turns its own
request into an `http` crate `Request`, and a `Response` back into its
own. Its row in the architecture table lists `fastly` and `http`, and it
is built for `wasm32-wasip1`, where a Compute service runs. It names
`moth`, the feature crates whose ports it gives, and the kit's adapters
for its host.

The crate is empty: it is TODO's P10.7.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
