# lunarlight-moth-lambda

Moth on AWS Lambda: requests through `lambda_runtime`, the store in
`store-dynamodb`, a queue in SQS, and scheduled jobs started by
EventBridge rules.

A host crate turns its own request into an `http` crate `Request`, and a
`Response` back into its own, and gives the application what its host
has. Its row in the architecture table lists `http`, `lambda_runtime` and
`tokio`, which `lambda_runtime` runs a function on. It names `moth`, the
feature crates whose ports it gives, and the kit's adapters for its host.

The crate is empty: it is TODO's P10.8.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
