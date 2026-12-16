# ADR-0006: A crate that asks more of a machine than the others gets a Cargo workspace of its own

**Status:** Accepted
**Date:** 2026-12-06

## Context

Everything in one Cargo workspace shares one lockfile, one `deny.toml`, one
set of lints and one toolchain, and `cargo` commands with `--workspace`
build all of it. That is what holds the components to one bar
([ADR-0001](0001-independent-components-in-layers.md)).

Four kinds of crate cannot live under those terms without changing them for
everyone:

- **The fuzz targets** build on the nightly toolchain with a sanitizer, and
  reaching a panic is what they are for. The workspace's lints forbid a
  panic, and its toolchain is pinned to a stable release.
- **The Fastly crates**, the adapters of egress and of KV and Moth's host,
  use Fastly's library, which brings second versions of crates the main
  workspace holds one of, and build for `wasm32-wasip1`. `deny.toml`
  refuses a duplicate.
- **The PHP extension** builds against a PHP with `php-config` and against
  libclang, and ext-php-rs's build tree brings licences and duplicates
  `deny.toml` refuses.
- **The Python extension** builds against a Python through PyO3, and
  maturin builds its wheels from it.

In the main workspace, each would make every contributor install what only
it needs, or loosen a rule for all crates so that one passes.

## Decision

1. **Such a crate is the root of a workspace of its own:** `fuzz/`,
   `standalone/lunarlight-egress-fastly/`,
   `standalone/lunarlight-moth-fastly/`,
   `standalone/lunarlight-store-fastly-kv/`, `bindings/php/` and
   `bindings/python/`. Each has its own `Cargo.lock`, and depends on the
   components by path, and Moth's Fastly host on the two Fastly adapters by
   path as well.

2. **No command of the main workspace needs what such a crate needs.**
   `just ci` runs without PHP, libclang, a Python, the nightly toolchain or
   Fastly's tools. Each workspace has a recipe and a CI job of its own, but
   those under `standalone/`, which all ask for the same: they share one
   script of gates (`standalone.sh <name>`), one recipe and one CI job run for
   each, over the list `lunarlight-arch standalone` prints from the table.

3. **A workspace of its own keeps the rules, apart from what it names.** Its
   lints are the main workspace's, but for the ones its manifest lifts and
   says why, and its `deny.toml` is the main one's plus the exceptions it
   lists with their reasons. Each Fastly crate checks both in a test of
   its own. The fuzz targets are the exception: the ban on panics does not
   hold there.

   `lunarlight-arch` reads every workspace below the root beside the root's
   own, from the list in its table:

   - `bindings/php`, `bindings/python` and `fuzz`;
   - `standalone/lunarlight-egress-fastly`,
     `standalone/lunarlight-moth-fastly` and
     `standalone/lunarlight-store-fastly-kv`;
   - the Rust probe the TypeScript redact package's tests ask for answers,
     `packages/ts/redact/test/rust/probe`, which nothing but its script
     builds.

   A manifest with a `[workspace]` table that the list leaves out
   fails, so a workspace cannot leave the rules by not being named. Each is
   held to its own `[workspace.dependencies]`, and commits its lockfile.

4. **A dependency both workspaces name is declared alike in both,** so the
   lockfiles agree on every crate they share. A component in either
   extension's graph that changes its dependencies updates that
   extension's lockfile, `bindings/php/Cargo.lock` or
   `bindings/python/Cargo.lock`, in the same commit.

## Alternatives

**One workspace, with exceptions in `deny.toml`.** It keeps one lockfile.
It lost because an exception in `deny.toml` holds for every crate: a
duplicate allowed for ext-php-rs is allowed for `redact` too, and nobody
would notice when it arrived there.

**One workspace, with the crates left out of `default-members`.** `cargo
build` would pass them over. It lost because `--workspace`, which clippy,
the suite, coverage and the mutants all use, builds them anyway, and the
lockfile is still shared.

**A repository of its own for each.** It lost because a binding changes
with the engine it carries, in the same commit, and a path dependency is
what lets it.

## Consequences

**There is a lockfile of crates to keep for each workspace,** and a
dependency update touches each that names the crate.

**A rule that reads one `cargo metadata` sees one workspace.** A rule that
is to hold in another workspace has to be pointed at it.

**A crate moves out only for a need of its machine or its dependency
tree,** never to escape a lint.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): the rules a workspace of its own still keeps
- SPEC 2.3 and SPEC 3
