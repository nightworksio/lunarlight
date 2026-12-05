# ADR-0005: `php-rs-parser` reads PHP and `syn` reads Rust; TypeScript waits

**Status:** Accepted
**Date:** 2026-12-04

## Context

`lunarlight-facts` answers what a source says, and each language is read by a
real parser. The component is a core crate, so a parser has to:

1. be published, with a licence and no open advisory that `deny.toml` refuses;
2. bring no second version of a crate already in the graph;
3. build on Rust 1.95, and for `wasm32-unknown-unknown` and `wasm32-wasip2`;
4. give the exact bytes of every node, because a caller edits files with them;
5. read on past a syntax error.

The table holds how each candidate does on its own: built for both wasm
targets, and checked with this repository's `deny.toml`. Two are not built,
because they need more exceptions than oxc or the same one. Where the newest
release needs a newer Rust than 1.95, the version is the newest one that does
not.

| Parser | Both wasm targets | `cargo deny` |
|--------|-------------------|--------------|
| Mago, `mago-syntax` 1.29.0 | its dependencies build | refuses it: two `strum`, three `syn`, `notify` under CC0-1.0, and `paste`, which is unmaintained |
| `tree-sitter` 0.27.2, for PHP and TypeScript | do not build: the C sources need a compiler for wasm and a C library | accepts it |
| `php-rs-parser` 0.30.1 | build | accepts it |
| oxc, `oxc_parser` 0.146.0 | build | refuses it: two `syn` |
| `swc_ecma_parser` 48.1.1 | not built | would refuse it: it is on the same `phf` macros as oxc |
| `biome_js_parser` 0.7.3 | not built | refuses it: eight duplicates and a licence |
| `syn` 3 | build | accepts it |

## Decision

1. **`php-rs-parser` reads PHP.** It is written in Rust, has no build script
   and five dependencies, recovers from errors, and knows the bytes of every
   key, value and literal. It reads 39,395 files of PHP, a framework and its
   libraries among them, without one false error.

2. **`syn` reads Rust.** It is in the graph beneath `serde`'s derive.

3. **TypeScript and JavaScript are not read.** oxc fits but for one duplicate:
   `phf_macros` 0.14.0 is on `syn` 2.0.119, and the rest of the graph is on
   `syn` 3. The model has a place for both languages.

4. **The versions are pinned exactly.** The component hands a caller the
   parser's tree, so another version of the parser is another type to them.

5. **The component bounds the depth, not the parser.** Each parser calls itself
   once for each level of a source. `php-rs-parser` stops at a depth that can
   take four megabytes of stack, and `syn` does not stop. A thread has two and
   a wasm module has one, and a process that passes the end of its stack is
   gone. So the tokens are read first, in a loop, and what nests too deep never
   reaches a parser.

## Alternatives

**Mago, with exceptions in `deny.toml`.** It has the most users. Its syntax
crate brings a file watcher, a thread pool and a report writer, 93 crates in
all, to a component that runs in a Worker.

**tree-sitter for all three languages.** It is one library with one query
language. It needs a C compiler for wasm, and a core crate builds with Rust
alone.

**oxc, with an exception for `syn` 2.** The duplicate is a macro that runs when
the component is built, and nothing of it is in what is shipped. An exception in
`deny.toml` is its own decision.

**A parser of our own.** A language's grammar is never finished.

## Consequences

**`php-rs-parser` is young and has one author.** The facts are this component's
own types and the vectors hold its answers, so another parser can take its place
without a change for anyone but the callers who read its tree.

**Where its tree is wrong, the component puts it right.** It leaves the modifiers
out of the bytes of a class, and a vector holds the correction.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): what a core crate is
- SPEC 2.1, principle 2, and SPEC 2.2, `lunarlight-facts`
