# lunarlight-audit

Layer 3, edges: who did what to what, and when, an audit log kept in a
key-value store every instance of a program writes to as one log.

An entry is written once and never changed, under a key of its own: the
log's prefix, the instant it was written and a random suffix, so that two
instances writing at the same instant each keep theirs, and a write that
finds its key taken writes nothing over it.

The instant is twenty decimal digits of nanoseconds since the Unix
epoch, which sort as the instants do, so the log reads back in the order
it was written by sorting its keys.

Each field is bounded, and an entry that holds one past its bound, an
empty actor or action, or a character that would not read as it is, is
refused rather than cut: an audit log that keeps part of what happened
says something else happened.

An actor and a target name people and things, and may be a credential,
such as a token a client was named by, so each is held as a `Secret`,
which prints as redacted, and is read with `Secret::expose`.

The log names no request and no application: a program that is no web
application keeps one as well, over the same store.

With the `problem` feature, which is off by default, an `AuditError`
explains itself as a `lunarlight_problem::Problem`, which Moth's core
answers as a problem document.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
