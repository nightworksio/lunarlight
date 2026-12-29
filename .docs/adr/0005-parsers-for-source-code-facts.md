# ADR-0005: `php-rs-parser` reads PHP, `syn` reads Rust and oxc reads TypeScript

**Status:** Accepted
**Date:** 2026-12-04

## Context

`lunarlight-facts` answers what a source says, and each language is read by a
real parser. The component is a core crate, so a parser has to:

1. be published, with a licence and no open advisory that `deny.toml` refuses;
2. bring no second version of a crate already in the graph;
3. build on Rust 1.98, and for `wasm32-unknown-unknown` and `wasm32-wasip2`;
4. give the exact bytes of every node, because a caller edits files with them;
5. read on past a syntax error.

The table holds how each candidate does on its own: built for both wasm
targets, and checked with this repository's `deny.toml`. Two are not built,
because they need more exceptions than oxc or the same one. Where the newest
release needs a newer Rust than 1.98, the version is the newest one that does
not.

| Parser | Both wasm targets | `cargo deny` |
|--------|-------------------|--------------|
| Mago, `mago-syntax` 1.29.0 | its dependencies build | refuses it: two `strum`, three `syn`, `notify` under CC0-1.0, and `paste`, which is unmaintained |
| `tree-sitter` 0.27.2, for PHP and TypeScript | do not build: the C sources need a compiler for wasm and a C library | accepts it |
| `php-rs-parser` 0.30.1 | build | accepts it |
| oxc, `oxc_parser` 0.163.0 | build | accepts it, with exceptions for a second `syn` and a second `phf` |
| `swc_ecma_parser` 48.1.1 | not built | would need the same exception: it is on the same `phf` macros as oxc |
| `biome_js_parser` 0.7.3 | not built | refuses it: eight duplicates and a licence |
| `syn` 3 | build | accepts it |

## Decision

1. **`php-rs-parser` reads PHP.** It is written in Rust, has no build script
   and five dependencies, recovers from errors, and knows the bytes of every
   key, value and literal. It reads 39,395 files of PHP, a framework and its
   libraries among them, without one false error.

2. **`syn` reads Rust.** It is in the graph beneath `serde`'s derive.

3. **oxc reads TypeScript and JavaScript,** with elements in them or without. It
   recovers from most errors, and what it does not recover from is read in
   parts. It is on `phf` 0.14, and the Postgres client beneath
   `lunarlight-store-postgres` is on 0.13, so `deny.toml` names the older as
   an exception until the client moves to 0.14.
   It reads 9,416 files of published packages and reports an error in
   two, which have one. Beneath it, `phf_macros` is on `syn` 2 and the rest of
   the graph is on `syn` 3. The second one is a macro that runs when the
   component is built, and nothing of it is in what is shipped, so `deny.toml`
   names that version as an exception.

4. **The component reads the template of a Vue component itself,** as a row of
   tags, text and expressions, and oxc reads the expressions. Text to translate
   is in templates as often as in scripts. Which element is in which is no
   fact, so this takes four hundred lines and no tree.

5. **The versions are pinned exactly.** The component hands a caller the
   parser's tree, so another version of the parser is another type to them.
   `syn` and `proc-macro2` are held to their major version alone: they are
   beneath `serde`'s derive, and the graph takes one of each, so a minor
   release of them adds and breaks nothing a caller is handed.

6. **The component bounds the depth, not the parser.** Each parser calls itself
   once for each level of a source. `php-rs-parser` stops at a depth that can
   take four megabytes of stack, and `syn` and oxc do not stop. A thread has two
   and a wasm module has one, and a process that passes the end of its stack is
   gone. So the tokens are read first, in a loop, and what nests too deep never
   reaches a parser. In JavaScript, only the parser knows whether a `/` divides
   or starts a regular expression. There, every reading the text allows is
   followed, and the parser's own is among them. The parser is given the source
   up to where the last reading ends, so one that the scan takes for wrong
   cannot carry it deeper than the scan has weighed. A test that puts a deep
   tail after random pieces of code finds no source that the parser reads
   deeper.

## Alternatives

**Mago, with exceptions in `deny.toml`.** It has the most users. Its syntax
crate brings a file watcher, a thread pool and a report writer, 93 crates in
all, to a component that runs in a Worker.

**tree-sitter for every language.** It is one library with one query
language. It needs a C compiler for wasm, and a core crate builds with Rust
alone.

**A parser of Vue's templates.** `fervid_parser` is a part of a compiler and
stands on swc, which is a second parser of JavaScript.

**A parser of our own.** A language's grammar is never finished.

## Consequences

**`php-rs-parser` is young and has one author.** The facts are this component's
own types and the vectors hold its answers, so another parser can take its place
without a change for anyone but the callers who read its tree.

**oxc moves with its releases,** and the workspace's oldest Rust with it: the
vectors say what each one changed.

**Where its tree is wrong, the component puts it right.** It leaves the modifiers
out of the bytes of a class, and a vector holds the correction.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): what a core crate is
- SPEC 2.1, principle 2, and SPEC 2.2, `lunarlight-facts`
