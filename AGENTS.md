# AGENTS.md — lunarlight

Read [SPEC.md](SPEC.md), then pick your package in [TODO.md](TODO.md). This
file holds only the rules that are true of this repository.

## What this repo is

Independent Rust components (take one, a few or all of them) plus their PHP
(the extension) and TypeScript (wasm + pure TS) twins. Code
may be taken from the owner's other projects. Never change them from here, and
never refer to them in code, comments, docs or commit messages. Their paths are
an internal note in `.planning/internal/`, which git ignores.

## The rules you cannot break

1. **No component depends on one placed at or above it**: a higher layer,
   or its own layer at its own rank or a higher one (SPEC §2.2).
   `lunarlight-arch` fails the build if one does.
2. **No runtime in a core crate.** Every core crate builds for
   `wasm32-unknown-unknown` and `wasm32-wasip2`. No tokio, no async-trait.
   Ports return `impl Future + Send`.
3. **Nothing can print a secret.** Any type that can hold a credential has a
   redacting `Debug`/`Display`, and serialising it needs an explicit `expose`.
4. **Same answer in every language.** An engine change updates
   `vectors/<component>/` in the batch of commits it is pushed in, and every
   implementation passes the vectors at that batch's last commit. Each
   commit builds on its own, so a crate, its vectors and each twin land as
   commits of their own; `vectors-touched` checks the pushed range. A
   twin's test reads its crate's constants from the crate's `tables.json`,
   never from Rust source.
5. `unsafe` is forbidden except in `bindings/php`, `bindings/c` and
   `bindings/wit/component`, where every block carries `// SAFETY:`. No `unwrap`/`expect`/`panic!`/`todo!`
   outside tests. No `#[allow]` in `src/`: change the code or the rule.

## Style

Doc comments say *why*, in plain sentences. A lifted piece of code keeps
its reasoning comments, adapted.

Docs, comments and ADRs describe what is, as if it had always been so: no "used
to", "no longer", "now" or "moved from". The exception is a quirk outside our
control that the next reader needs to know about. Until the first release is
tagged, an ADR is changed in place and renumbered, never superseded.

## How work lands

As signed, signed-off, atomic commits, pushed in batches. A batch is pushed
to `main`, and the gate runs there on each push.

A commit is one change to one package, the tree builds at every one of them,
and its subject is `type(scope): subject`, which `git-cliff` groups each
component's changelog by. Several agents share the one checkout, so a
commit takes exactly the paths it names and nothing else that is in the
tree.

`just ci` before a push. The heavy checks (coverage, the mutants, the
vectors in every language) run in CI over each pushed batch of commits, and
a package's box in TODO.md is ticked once its batch passes.

## Agent definitions

The Claude Code agents named in TODO.md are defined in [`agents/`](agents/).
Install them once with `mkdir -p .claude/agents && cp agents/*.md .claude/agents/`.
