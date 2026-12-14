# lunarlight-moth-workers

Moth on Cloudflare Workers: requests through `worker`, egress through
`egress-workers`, the store in `store-d1` or `store-durable-object`, cron
triggers, Workers Queues, and connections held in a Durable Object.

A host crate turns its own request into an `http` crate `Request`, and a
`Response` back into its own, and gives the application what its host
has. Its row in the architecture table lists `http` and `worker`, and it
is built for `wasm32-unknown-unknown`, where a Worker runs. A Worker's
values are not `Send`, so it wraps them as `egress-workers` does. It
names `moth`, the feature crates whose ports it gives, and the kit's
adapters for its host.

The crate is empty: it is TODO's P10.5.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
