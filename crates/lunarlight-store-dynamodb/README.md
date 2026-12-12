# lunarlight-store-dynamodb

Layer 3, edges, adapter: the key-value port over an Amazon DynamoDB table.

`DynamoDb` is a `Kv` that calls DynamoDB's own API
through any `Http` and signs each request itself, with
AWS Signature Version 4 from `lunarlight-aws`. So it needs no SDK, and runs
wherever something can send a request. A table is reached in its region's
partition, or at the endpoint the caller or the platform names.

Each write's versionstamp is drawn through `lunarlight-rand`'s port, or,
for a store made with `DynamoDb::with_nonce`, made from the process's nonce
and a count of the writes made from it, so that nothing is drawn and no
generator is needed.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
