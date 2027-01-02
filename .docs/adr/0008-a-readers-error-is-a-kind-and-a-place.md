# ADR-0008: A reader's error is a kind and a place, and never a part of what it read

**Status:** Accepted
**Date:** 2026-12-06

## Context

`json`, `xml`, `markdown` and `feed` read text that someone else wrote. When they refuse it, the caller wants to know what is wrong and
where.

The usual error quotes the text: `unexpected token "sk_live_…" at line 3`.
A document may hold anything its author put there, a credential included,
and an error is the thing most often logged, shown to a user and sent to
an error tracker. Rule 3 says nothing can print a secret. An error that
quotes its input can.

The same errors are answers shared across languages
([ADR-0003](0003-one-answer-in-three-languages.md)), so whatever identifies
one has to be the same in Rust, PHP and TypeScript.

## Decision

1. **An error says what kind it is.** A `Kind` is a closed set of cases
   with one `snake_case` name each, which is the name a vector expects.

2. **An error says where, as a `Place`:** the byte offset and the line,
   from `lunarlight-lines`. It is written `line 3`, and an error's message
   starts with it. A place is two numbers, so it may be printed anywhere.

3. **An error holds no part of the text.** No token, no key, no value and
   no name from the document is in its fields, its `Display` or its
   `Debug`. A caller that wants to show the line has the text and the
   offset.

4. **A limit that was passed says which limit, and what it was set to,**
   not how far the text went past it. The bound is the field `most`, as a
   `Limits` answers it from `most_<bound>()`.

## Alternatives

**Quote a short piece of the text, cut to a few bytes.** It is what makes
an error easy to read. It lost because a credential is a few bytes, and no
cut knows which bytes they are.

**A line and a column.** Editors show both. It lost because a column
counts bytes, characters or UTF-16 code units depending on who reads it,
and each reader would have to pick. A byte offset is exact, and
`lunarlight-lines` turns it into the column the caller's editor counts.

**An error enum per reader with free fields.** Each reader could say more
about its own format. It lost because the fields are where a part of the
document gets in, and because a caller that handles every reader's errors
alike would handle each shape apart.

## Consequences

**A message is plainer than a parser's usually is.** It names the kind and
the line, and the caller shows the line if it may be shown.

**The same error is safe in a log, a `Problem` and a vector,** with no
redaction step that could be forgotten.

**`statement` and `schedule` keep the rule without the shape.** Each has
an enum of its own and never the text in it: `statement`'s error names a
line or a limit, and `schedule`'s the field of a cron expression it is
about, or a limit, without a `Place`, since an expression is one short
line.

**`promql` is an exception to item 2: its `Error` says a line and a column,
`1:5`, beside the byte.** Prometheus' HTTP API words an error and a note so,
and the bodies of its answers are Prometheus' text, which a client compares.

The line is ended by `\n` alone and the column counts bytes, as Prometheus
counts them, and both are `lunarlight-lines`' `Position` of the byte. An error
about the query as a whole, as a limit passed while it is answered, has no
place.

**`locale` is an exception to item 3: its `TagError` holds the part of the tag
it refuses.** A subtag is what makes the refusal readable, as in `"nl_BE"
cannot be where it is in a language tag`, and the part is bounded, since no tag
longer than 128 bytes is read.

The message escapes it, what the error says in no language marks it `private`,
and its `Debug`, which is what a log takes, gives the kind and the part's
length only.

**A reader whose error is about a stretch of the text keeps its end beside the
`Place`.** `messageformat`'s errors are a kind, the `Place` of their first byte
and the byte after their last, `[kind, line, start, end]` in its vectors, since
what is wrong in a message is an expression or a declaration and not one byte.

A message's lines end at `\n`, `\r\n` and a lone `\r`; a `Plural-Forms`
header's at `\n` and `\r\n`, as gettext splits it.

**A writer keeps the rule with the place of what it was handed.**
`exposition`'s `WriteError` is a `WriteKind` and the family's place in the
slice it was given, with no name in it, since what it refuses is a family
and not a byte of a text.

**A reader keeps its own line-end rule,** and says which in its
documentation: a line is counted as the format's own tools count it.

**A reader of bytes places a fault in the bytes it was handed.** `csv`
refuses a row at the byte of the file it starts at, read back through the
decoding, so a row of UTF-16 or Windows-1252 is at the byte it was sent
as, and a file too large at the limit.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): an expected failure is a kind
- SPEC 2.1, principles 4 and 5, and SPEC 2.2, `lunarlight-lines`
