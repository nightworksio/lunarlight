# AGENTS.md — lunarlight

Read [SPEC.md](SPEC.md), then pick your package in [TODO.md](TODO.md). This
file holds only the rules that are true of this repository.

## What this repo is

Independent Rust components (Symfony-style: take what you need) plus their PHP
(extension + polyfills) and TypeScript (wasm + pure TS) twins. Code
may be taken from the owner's other projects. Never change them from here, and
never refer to them in code, comments, docs or commit messages. Their paths are
an internal note in `.planning/internal/`, which git ignores.

## The rules you cannot break

1. **No component depends on one in its own or a higher layer** (SPEC §2.2).
   `lunarlight-arch` fails the build if one does.
2. **No runtime in a core crate.** Every core crate builds for
   `wasm32-unknown-unknown` and `wasm32-wasip2`. No tokio, no async-trait.
   Ports return `impl Future + Send`.
3. **Nothing can print a secret.** Any type that can hold a credential has a
   redacting `Debug`/`Display`, and serialising it needs an explicit `expose`.
4. **Same answer in every language.** An engine change updates
   `vectors/<component>/` in the same PR, and every implementation passes it.
5. `unsafe` is forbidden except in `bindings/php`, where every block carries
   `// SAFETY:`. No `unwrap`/`expect`/`panic!`/`todo!` outside tests. No
   `#[allow]` in `src/`: change the code or the rule.

## Style

Doc comments say *why*, in plain sentences. A lifted piece of code keeps
its reasoning comments, adapted.

Docs, comments and ADRs describe what is, as if it had always been so: no "used
to", "no longer", "now" or "moved from". The exception is a quirk outside our
control that the next reader needs to know about. Until the first release is
tagged, an ADR is changed in place and renumbered, never superseded.

## Before you open a PR

`just ci`. Tick your box in TODO.md in the same PR. One package per PR. Work in
a worktree, and remove it once the PR merges.

## Agent definitions

The Claude Code agents named in TODO.md are defined in [`agents/`](agents/).
Install them once with `mkdir -p .claude/agents && cp agents/*.md .claude/agents/`.
