# lunarlight-moth-workflow

Moth's workflows: steps that survive a restart, each run once and its
answer kept.

On a host without workflows of its own the steps are held by the store's
lease, and on Cloudflare Workers by Cloudflare's Workflows. A feature
crate is a part an application may leave out, so it names `moth` and the
components and no other feature crate, builds for both wasm32 targets,
and reaches no runtime. Its row in the architecture table lists no
outside crate.

The crate is empty: it is TODO's P10.19.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
