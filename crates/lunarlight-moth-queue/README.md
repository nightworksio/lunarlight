# lunarlight-moth-queue

Moth's queues: a queue's name, the type of its messages and a handler,
each message that fails tried again by `backoff`'s and `pace`'s rules,
and set aside after its last try.

A host gives the queue it has: Workers Queues on Cloudflare Workers, SQS
on AWS Lambda, and a table in the SQL store natively and on Spin. A
feature crate is a part an application may leave out, so it names `moth`
and the components and no other feature crate, builds for both wasm32
targets, and reaches no runtime. Its row in the architecture table lists
no outside crate.

The crate is empty: it is TODO's P10.11.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
