# lunarlight-store-dynamodb

Layer 3, edges, adapter: the key-value port over an Amazon DynamoDB table.

`DynamoDb` is a `Kv` that calls DynamoDB's own API
through any `Http` and signs each request itself, with
AWS Signature Version 4 from `lunarlight-aws`. So it needs no SDK, and runs
wherever something can send a request. A table is reached in its region's
partition, or at the endpoint the caller or the platform names.

Each write's versionstamp is drawn through `lunarlight-rand`'s port, or,
for a store with a nonce, made from the process's nonce
and a count of the writes made from it, so that nothing is drawn and no
generator is needed.

The table is one that every host reaches in one region, or a global table with
multi-Region strong consistency, as whoever makes the store says by the name
of `DynamoDb::one_region_or_mrsc`. A global table of any other kind, reached
in several regions, lets a writer through in each, so it keeps neither a lease
nor a sign-in.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
