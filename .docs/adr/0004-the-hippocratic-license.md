# ADR-0004: Lunarlight is source-available under the Hippocratic License 3.0

**Status:** Accepted
**Date:** 2026-12-04

## Context

The components hold credentials, scrub logs, decide which hosts may be
called and read bank statements. That is code whose users need to read it,
so the source is published. The question is under which terms.

## Decision

1. **Every crate, package and binding in this repository is under the
   Hippocratic License 3.0.** `LICENSE.md` is its text,
   verbatim.

2. **Lunarlight is described as source-available, never as open source.**
   The licence restricts fields of use, which the Open Source Definition
   forbids. The README and [`NOTICE.md`](../../NOTICE.md) say so in plain
   words.

3. **A manifest names the licence by SPDX's form for one its list lacks:**
   every crate, Composer and npm package says
   `LicenseRef-Hippocratic-3.0`, whose text is `LICENSE.md`.

4. **cargo-deny judges the workspace's own crates as every other;**
   `deny.toml` allows the id. Every dependency is held to the allow-list
   of permissive licences in it.

## Alternatives

**`MIT OR Apache-2.0`.** It is what the Rust ecosystem expects, and it would
let a permissively licensed project adopt a component with no licence question.
It lost because it sets no limit on what the code is used for, and the
Hippocratic License does.

**A different licence per component.** It lost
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

**Each published crate, Composer and npm package carries the licence's
text.** The release copies `LICENSE.md` into each before it is packaged,
and a release check fails a package that lacks it.

**A project that builds on Lunarlight needs no `clarify` entry of its
own** for a Lunarlight crate: its `cargo deny` reads the id from the
manifest.

## Related

- [`NOTICE.md`](../../NOTICE.md): the choice in plain language
- SPEC 1.5
