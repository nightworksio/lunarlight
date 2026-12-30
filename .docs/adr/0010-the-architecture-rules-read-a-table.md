# ADR-0010: The architecture rules are functions of a table the caller hands them

**Status:** Accepted
**Date:** 2026-12-06

## Context

`lunarlight-arch` holds the rules of AGENTS.md as tests
([ADR-0001](0001-independent-components-in-layers.md)). Each rule needs
facts: which layer a crate is in and at which rank, whether it is a
backend or an adapter, which sibling it may name, whether it may hold `unsafe`, which
runtimes no core crate may reach.

Any workspace of independent crates in layers needs the same rules, with
other crates and other layers. Where the facts are written into the rules,
a second workspace can only have them by copying the code, and a rule
fixed in one copy stays broken in the next. That is the problem Lunarlight
exists to end (SPEC 1.3).

## Decision

1. **A rule is a function of a `Table` and a `Workspace`** that answers
   every place the workspace breaks it. It reads no fact of its own and
   prints nothing. A test asserts that the answer is empty.

2. **A table is plain data,** built when the crate that holds it is
   compiled: a `Row` for each crate, with its layer, its rank within it,
   its role, the siblings it may name, whether it may hold `unsafe` and which bans on
   ambient I/O it lifts, and beside the rows what no core crate may reach
   and what is only ever a development or an optional dependency.

3. **A layer is the caller's own type.** Any type with an order serves, and
   a crate may name a crate whose layer compares as less than its own. An
   enum whose variants are listed lowest first reads best.

4. **Lunarlight's facts are one such table,** `table::TABLE` in
   `crates/lunarlight-arch/src/table.rs`. It is the one place that places
   a crate, and SPEC 2.2 is its prose form.

5. **Another workspace names the crate as a development dependency,** by
   git or by path, writes its own table with its own layers, and has one
   test per rule. The crate is not published.

## Alternatives

**The facts in the rules, as constants.** It is the shortest code for one
workspace. It lost because it is what made the copies: a second workspace
could only use the rules by editing them.

**A configuration file, read at test time.** Another workspace would then
write TOML and no Rust. It lost because a layer in a file is a string, and
a misspelt one is found when the test runs, or not at all. A table in Rust
is checked by the compiler, and a layer is a type.

**A trait the caller implements.** It would let a workspace compute its
facts. It lost because nothing needs computing: every fact is known when
the table is written, and a `const` table can be read by a build step as
well as by a test.

## Consequences

**A rule added here holds in every workspace that uses the crate,** on its
next update.

**A finding's wording is Lunarlight's.** Another workspace matches on the
rule and the place a finding names, not on its text.

**A fact that only Lunarlight has is still a field of the table,** which
another workspace leaves empty.

## Related

- [ADR-0001](0001-independent-components-in-layers.md): the rules the table states
- [`crates/lunarlight-arch/README.md`](../../crates/lunarlight-arch/README.md): how another workspace uses it
