# ADR-0019: What a stranger sends is read within a bound, and a bound has one name and one shape

**Status:** Accepted
**Date:** 2027-01-01

## Context

Most of the kit reads what somebody else wrote: a request, a bank's file, a
language tag, an archive. A reader without a bound is as slow, and as large in
memory, as its worst input.

So every reader has bounds, and a caller raises or lowers some of them. Written
by each crate for itself, one is `MAX_BYTES`, the next `limit`, the third an
argument of the function, and a caller of ten readers looks up ten answers to
one question.

## Decision

1. **A bound a crate fixes is a public constant named `MOST_<WHAT>`.** No other
   word is used for it: not `MAX`, `LIMIT`, `LONGEST` or `DEEPEST`.

2. **Bounds a caller may set are a `Limits` of the crate's own.** Its fields are
   private. `new()` and `Default` give the crate's own, each bound has a setter
   named after it that answers new limits, and `most_<bound>()` answers it.

3. **The bounds a reader starts with fit its ordinary use,** so a caller who
   sets none is still held to some.

4. **A bound is checked before the work it bounds,** and what passes one is
   refused, never read in part as if it were whole: the refusal names the limit and what it was set
   to ([ADR-0008](0008-a-readers-error-is-a-kind-and-a-place.md)). A reader of
   a header passes over the entry that is too long, as a header is one of many
   and its sender is not told.

5. **A twin has the same bounds by the same names in its own casing,** and
   reads the fixed ones from the crate's `tables.json` in a test.

6. **The names and the shape are held by a test** in `lunarlight-arch`.

## Alternatives

**One `Limits` for the kit, with bytes, depth and the rest.** A caller would
fill it in once. It lost because most of its fields would mean nothing to most
readers, and a field that is passed over reads as a promise that is kept.

**Each bound an argument of the function.** Nobody could call a reader without
choosing. It lost because a reader that gains a bound then breaks every caller,
and because most callers would copy a number they have no opinion on.

**Public fields.** It is less code for a reader of Rust. It lost because a field
added breaks whoever wrote the struct out, and because a binding hands a bound
over by its name, which a method has in every language.

**No bound, and a timeout around the call.** It lost because a reader does not
wait, so nothing interrupts it, and because memory is spent before time is.

## Consequences

**Whoever has set one reader's bounds can set any other's.**

**A legitimate input is refused now and then,** and the refusal says which bound
to raise.

**A bound is part of the answer.** One that changes is an engine change, with
its vectors and its twins.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): the same answer in every language
- SPEC 2.1, which names the shape
