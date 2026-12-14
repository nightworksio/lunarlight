# lunarlight-moth

Moth's core: the router, an application's context and its extractors,
the pipeline, and the entry points an application is declared with.

Moth is a framework built over Lunarlight's components, for whoever wants
one; none of the components names it. An application declares its
routes, jobs, queues, webhooks, commands, ports and config once, and a
host crate runs it natively, on Cloudflare Workers, on Spin, on Fastly
Compute or on AWS Lambda. What each host does differently is its host
crate's to know, and the application names none of it.

The core keeps the components' rules, so that it runs wherever they do:
it builds for `wasm32-unknown-unknown` and `wasm32-wasip2`, reaches no
runtime, and a handler returns `impl Future + Send`, as a component's
port does. The one outside crate its row in the architecture table lists
is `http`, whose types the router routes over.

The crate is empty: the router and the context are TODO's P10.2, and the
pipeline is P10.3.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
