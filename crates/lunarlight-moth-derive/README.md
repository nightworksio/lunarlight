# lunarlight-moth-derive

Moth's derives: each writes an `impl` an application otherwise writes by
hand, a line for each field of a struct.

Nothing needs this crate. Each trait a derive writes is written by hand
against public API, as the documentation of its own crate shows first,
and a derive writes that same `impl` and nothing else.

No crate of Moth names this one, for its tests either: it stands above
every other in the architecture table, alone, and an application that
wants the shorter spelling names it beside the crate whose trait it
derives. Its row lists the three outside crates a procedural macro is
written with, `proc-macro2`, `quote` and `syn`.

A procedural macro is built for the machine that compiles an
application and runs in the compiler, so this is no core crate: no
wasm32 build compiles it, and it is in no application that runs.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
