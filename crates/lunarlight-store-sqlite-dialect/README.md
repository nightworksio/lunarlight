# lunarlight-store-sqlite-dialect

Layer 3, edges, runtime adapter: what the backends over SQLite read
alike.

It is written once for all of them: those that call the C library, which
answers with a code's number; those behind a JavaScript binding, whose
message ends in the code's name; and those behind a host that hands over
SQLite's message alone. It is a crate of its own so that the ports of
`lunarlight-store` hold nothing of one database, and a store that keeps
no SQLite builds none of it.

A `StoreError` says whether the same call may work the next time. Of
SQLite's failures, those another process or the disk was in the way of
may, and the rest will not. And once a statement runs, what SQLite says
may quote a value, such as a path that is not a JSON path, so a backend
tells the code's name in its place, but for the constraints whose message
is about the table alone and for what quotes the statement's own text.

A binding that is handed a text runs every statement in it, and binds the
values to the last. `checked` holds each statement to being one, and to
leaving the transaction to the store, before any is run.

What a backend asks SQLite for itself is written here too: how many rows
a statement changed, which `own_changes` tells of SQLite's counts and
`moved` and `changed` read of them as values, and the refusal of a
column that holds a fraction, which `fraction` words alike for every
backend.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
