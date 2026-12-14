# lunarlight-moth-cli

Moth's commands: the same application built as a command-line program,
for migrations, administration and a tool's own commands.

A feature crate is a part an application may leave out, so it names
`moth` and the components and no other feature crate, builds for both
wasm32 targets, and reaches no runtime. The one outside crate its row in
the architecture table lists is `clap`, which reads the command line.

The crate is empty: it is TODO's P10.13.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
