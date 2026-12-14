# lunarlight-moth-otel

Moth's tracing: a span for each request and job, sent over OTLP where the
host lets it, each attribute through `redact` first, so that no span
carries a credential.

A feature crate is a part an application may leave out, so it names
`moth` and the components and no other feature crate, builds for both
wasm32 targets, and reaches no runtime: a span leaves through the host's
egress. Its row in the architecture table lists no outside crate.

The crate is empty: it is TODO's P10.22.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
