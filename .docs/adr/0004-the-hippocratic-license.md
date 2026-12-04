# ADR-0004: Lunarlight is source-available under the Hippocratic License 3.0

**Status:** Accepted
**Date:** 2026-12-04

## Context

Lunarlight lifts code that was published under different terms, some of it
permissive. The statement readers and much of the redactor were already under
the Hippocratic License 3.0, and that licence travels with the code.

The components hold credentials, scrub logs, decide which hosts may be
called and read bank statements. That is code whose users need to read it,
so publishing the source was never in question. The question was under
which terms.

## Decision

1. **Every crate, package and binding in this repository is under the
   Hippocratic License 3.0.** `LICENSE.md` is its text,
   verbatim.

2. **Lunarlight is described as source-available, never as open source.**
   The licence restricts fields of use, which the Open Source Definition
   forbids. The README and [`NOTICE.md`](../../NOTICE.md) say so in plain
   words.

3. **A manifest names the licence by file.** There is no SPDX identifier for
   version 3.0 yet, so each crate has `license-file = "LICENSE.md"`. The
   Composer and npm packages will say `Hippocratic-3.0`.

4. **cargo-deny does not judge the workspace's own crates** while they are
   unpublished. Every dependency is still held to the allow-list of
   permissive licences in `deny.toml`.

## Alternatives

**`MIT OR Apache-2.0`.** It is what the Rust ecosystem expects, and it would
let a permissively licensed project adopt a component with no licence question.
It lost because code already under the Hippocratic License cannot be relicensed permissively by moving it,
and rewriting the statement readers from nothing to change their licence
would discard the bank quirks that are their whole value.

**A different licence per component, following its source.** It lost
because a later change that moves a helper between two components would be
a licensing event, and because a user would have to read fifteen licences
to take three crates.

**AGPL or another OSI-approved copyleft licence.** It lost because it
answers another question. Copyleft governs what a user must publish. The
Hippocratic License governs what the code may be used for, which is the
duty this project chose to state.

## Consequences

**Some users cannot take Lunarlight.** A company whose procurement requires
an OSI-approved licence will not adopt it, and NOTICE.md says so rather
than leaving them to find out.

**A permissively licensed project has a licence question to answer first.** One that depends on a Hippocratic component ships a combined
work under both terms. That is decided in that project's repository, before any
component is adopted there.

**Publishing to crates.io at 0.1.0 needs each crate to carry the licence
file,** since `license-file` is resolved per crate. The release package
handles it, and `deny.toml` gains a `clarify` entry per crate at the same
time.

## Related

- [`NOTICE.md`](../../NOTICE.md): the choice in plain language
- SPEC 1.5
