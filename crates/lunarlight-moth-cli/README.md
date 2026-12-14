# lunarlight-moth-cli

Moth's commands: the same application built as a command-line program,
for migrations, administration and a tool's own commands.

It is a tool that drives an application, so it stands on the hosts'
line: it names `moth`, the components and the feature crates whose
commands it runs, the migrations of `moth-sql` among them. It is a core
crate all the same, so it builds for both wasm32 targets and reaches no
runtime. The one outside crate its row in the architecture table lists
is `clap`, which reads the command line.

The crate is empty: it is TODO's P10.13.

## Moth

A crate of [Moth](../../.docs/spec/moth.md), the framework built over
[Lunarlight](../../README.md)'s components, none of which names it. It is
source-available under the [Hippocratic License 3.0](../../LICENSE.md), which
is not an open-source licence; [NOTICE.md](../../NOTICE.md) says why.
