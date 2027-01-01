# lunarlight-store-js

Layer 3, edges, runtime adapter: what every SQLite behind a JavaScript
binding has in common.

Such a database takes and gives JavaScript's values, runs every statement of
a text it was given, and says what went wrong in a sentence. The backends that
reach one through its binding are written with what is here, so that they
answer as the native ones do, and a change to it is no change to the ports of
`lunarlight-store`.

Every binding runs each statement of a text it is given, so each holds
its statements to being one by `lunarlight-store-sqlite-dialect`'s
`checked`, as every backend over SQLite does.
`failed` words what the database said without a value it said it
about, and `number` and `integer` carry an integer exactly or not at
all, the second naming the column it would not read.

On `wasm32-unknown-unknown`, `bound`, `read` and `message` convert
values and what was thrown, and `member` reads a member of what a
binding answers.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
