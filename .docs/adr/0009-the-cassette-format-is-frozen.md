# ADR-0009: Version 1 of the cassette format is frozen, and gains only optional fields

**Status:** Accepted
**Date:** 2026-12-05

## Context

A cassette is one JSON file with the HTTP exchanges a test made, its
secrets taken out. The files are committed to the repositories of the
projects that record them, and are read there by the Rust crate, the PHP
package and the TypeScript package, each at whatever version that project
has installed. Other tools store the format too.

So a cassette outlives the reader that wrote it, and a change to the
format reaches files and readers this repository never sees. A reader that
guesses at a file it does not understand replays the wrong exchange, and a
test passes that should not.

## Decision

1. **The format is `version: 1`,** defined by
   `schemas/cassette.schema.json`, **and it is frozen.** Nothing version 1
   says changes its meaning, and no field of it is removed or made
   required.

2. **Version 1 gains only optional fields that a reader may ignore.** A
   reader of version 1 passes over a field it does not know, and replays
   the file as it would without it.

3. **Anything else is version 2:** a field a reader must understand, a
   field that changes what another means, a new required field, another
   shape for a body, a header or a URL.

4. **A reader refuses any version but its own.** It does not guess. The
   refusal names the version the file says and nothing else of it.

5. **What is frozen with it:** a body is its exact text, cut into lines,
   or base64 where it is not UTF-8; headers are a list of `Name: value`
   lines, in order, with repeats; the URL is one string, as it was sent; a
   secret reads `[REDACTED]`, or `[REDACTED:NAME]`; an exchange with no
   answer names one of the failures `lunarlight-http` names; each hop of a
   redirect is an exchange of its own; and an exchange has no id but its
   place in the file.

## Alternatives

**Refuse a field the reader does not know.** A typing mistake in a
hand-written cassette would be caught. It lost because every addition
would then break every older reader, and each addition would be a new
version.

**A minor version in the file, `1.1`.** A reader could tell what a file
uses. It lost because a field a reader may ignore needs no number, and a
field it may not ignore is not minor.

**Bodies of JSON stored as JSON.** A diff would read better. It lost
because JSON written again changes `10.50`, large numbers and repeated
keys, and a signature over the body then fails on replay.

**Matching rules in the file.** A cassette would say how it is matched. It
lost because the rules would be a small language built three times, so
matching is the test's, and the file fixes only the order.

## Consequences

**A cassette recorded today replays under every later 1.x reader,** in all
three languages.

**A change to how the Rust crate writes a cassette keeps version 1 byte
for byte,** or it is not made.

**Version 2, when it comes, is read beside version 1,** not in place of
it: the files of version 1 stay where they are.

## Related

- [`schemas/cassette.schema.json`](../../schemas/cassette.schema.json): the format
- SPEC 2.2, `lunarlight-cassette`
