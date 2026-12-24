# lunarlight-store-postgres-dialect

Layer 3, edges, runtime adapter: what the backends over Postgres read
alike.

A backend over Postgres names this crate for which of the server's
errors may work later, how an error is worded and kept, how many
parameters a statement has, the refusal of a column of a type no value
holds, and the longest timeout. Each is `lunarlight-store`'s, in its
`postgres` module, and is handed on here under a name of its own.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
