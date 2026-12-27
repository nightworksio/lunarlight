# lunarlight-store-postgres-dialect

Layer 3, edges, runtime adapter: what the backends over Postgres read
alike.

It is written once for all of them: a driver that speaks Postgres's
protocol itself, and a host that hands over what the server said in
fields of its own. It is a crate of its own so that the ports of
`lunarlight-store` hold nothing of one database, and a store that keeps
no Postgres builds none of it.

A `StoreError` says whether the same call may work the next time.
Postgres says so by the class of its SQLSTATE, the code's first two
characters: an error of a class of `MAY_WORK_LATER` is about the
moment, and any other about the statement.

Once a statement runs, what Postgres says quotes the value it could not
read, and while a connection is made it quotes the login. So a backend
tells the code and the constraint in its place, as `named` words them,
and keeps what the server said in the error's `Said`: a `Reported`
is what it said, and `Reported::told` is that as a store's error.

A backend that is asked to by `Quoting::Messages` writes the server's
message beside the code, as `Reported::worded` words it, for the
errors whose messages name no row's data alone: those of `QUOTED`.

A host that runs a statement without saying how many parameters it has
answers too few or too many values in its driver's words, which say
neither that the statement was refused nor which one it was. `checked`
counts them in each statement's text before any is run, and `bound`
words the refusal alike for a backend that asks the server instead.

A backend of either kind holds each statement to leaving the transaction
to the store through `uncontrolled`, which `checked` calls, so that
none ends it early.

A standby answers what was there before the last write, for as long as it
lags. A backend asks `IN_RECOVERY` on each connection it makes, or is told
by the server, and refuses one with `standby`.

The refusal of a column of a type no `Value`
holds is here too, which `typed` words alike for every backend, and
the longest timeout Postgres holds, as a wait (`MOST_TIMEOUT`) and as
a span of time on a clock (`MOST_TIMEOUT_SIGNED`).

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
