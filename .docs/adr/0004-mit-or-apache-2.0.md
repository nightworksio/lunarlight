# ADR-0004: Lunarlight is open source under MIT or Apache-2.0, as its user chooses

**Status:** Accepted
**Date:** 2026-12-27

## Context

The components hold credentials, scrub logs, decide which hosts may be
called, verify who is calling and read bank statements. Code with that job
earns trust by being read, so the source is published. The question is
under which terms.

They are also made to be taken one at a time into somebody else's
application, whose own licence is usually a permissive one.

## Decision

1. **Every crate, package and binding in this repository is under the MIT
   licence or the Apache License 2.0, as whoever takes it chooses.**
   `LICENSE-MIT` and `LICENSE-APACHE` are their texts, word for word.

2. **A manifest names both by SPDX's expression, `MIT OR Apache-2.0`.**
   Composer reads a list of licences as a choice, so a `composer.json`
   lists the two.

3. **Every archive a release makes carries both texts and `NOTICE.md`,**
   which holds the attributions of what others wrote.
   `.github/scripts/licences.py` puts them there, and fails an archive that
   lacks one.

   A binary holds crates of others too, and Rust's standard library, whose
   licences ask that their texts go along. `.github/scripts/third_party.py`
   writes them with cargo-about, from the lock, the target and the features
   the binary is built with. They are packed as `NOTICE-THIRD-PARTY.txt`, and
   an archive that holds a binary without it fails as well.

4. **cargo-deny judges the workspace's own crates as every other,** by the
   allow-list of permissive licences in `deny.toml`.

5. **A contribution is made under both licences,** as section 5 of the
   Apache License has it, with no agreement to sign (`CONTRIBUTING.md`).

6. **What the project hopes its code is used for is a request, on a page of
   its own, [`ETHICS.md`](../../ETHICS.md).** It is no part of either
   licence and binds nobody. No licence text, licence field or notice names
   it, which a test holds.

## Why

- **It is what the ecosystem expects.** Most Rust crates are under these two,
  and so is nearly everything Lunarlight builds on.
- **The Apache License grants the patents** a contributor holds on what they
  contributed. The MIT licence says nothing of them.
- **The MIT licence is there beside it** for a project that cannot take the
  Apache License, as one under GPL-2.0 alone cannot.
- **An application under a permissive licence takes a component with no
  question to answer,** and so does a company that asks for a licence the
  Open Source Initiative approved.

## What it gives up

**There is no limit on what the code is used for.** The Open Source
Definition allows none, so a licence that sets one is not an open-source
licence. Somebody may use this code for what the project would refuse to
help with. What is left to the project is to ask, and to keep its own time,
support and name away from it, which `ETHICS.md` does.

## Alternatives

**The Hippocratic License 3.0.** It binds whoever uses the code to standards
of human rights. It lost because that is a limit on use: an application
under a permissive licence would ship a combined work under both terms,
and a company that asks for an approved licence could not take a component
at all.

**One of the two alone.** MIT alone grants no patents in words. Apache-2.0
alone keeps out the projects that cannot take it. Together they cost one
more file.

**AGPL or another copyleft licence.** It lost because it governs what a
user publishes of their own, and a component that asks that of an
application is one the application does not take.

**A different licence per component.** It lost because moving a helper
between two components would be a licensing event, and because a user would
read fifteen licences to take three crates.

**A clause about use, added to one of the two.** It lost because the licence
would then be neither of them: no longer open source, and a text of our own
for every user to have read by a lawyer.

## Consequences

**The work of others stays under its own licence.** `NOTICE.md` lists it. A
directory with a licence of its own, as some suites of test vectors have,
is under that one.

**A project that builds on Lunarlight needs no entry of its own** for a
Lunarlight crate where its `cargo deny` allows either licence.

## Related

- [`NOTICE.md`](../../NOTICE.md): the attributions
- [`ETHICS.md`](../../ETHICS.md): the request
- [SPEC](../../SPEC.md) 1.5
