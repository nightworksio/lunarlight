# ADR-0007: A component has PHP and TypeScript twins only where an application in that language needs its answer

**Status:** Accepted
**Date:** 2026-12-06

## Context

[ADR-0003](0003-one-answer-in-three-languages.md) holds every
implementation of a component to the same vectors. It does not say which
components have more than one implementation. A twin is a second and a
third codebase, each tested and mutation-tested as hard as the first, so
"every component in every language" would triple the work for components
nobody calls from PHP or TypeScript.

The components differ in who calls them. A webhook is verified inside the
PHP or TypeScript application that receives it. A source file is read for
its facts by a tool, and the tools are Rust.

## Decision

1. **A component has twins where a PHP or TypeScript application needs its
   answer while it runs.** That is the engines an application calls
   (`redact`, `webhook`, `statement`, `messageformat`), `locale`, the
   requests and sessions it holds with other services (`oauth`, `mail`,
   `gateway`, `forge`, `activitypub`), the values those are written with
   (`secret`, `clock`, `shown`, `backoff`, `problem`, `json`, `http`,
   `codegen`, `schedule`, `crypto` and its adapter), the text an
   application reads where it runs (`yaml`, `sse`, `config`), and the
   formats that cross between languages (`cassette`, `doctor`). `glob` and
   `codeowners` have a PHP twin alone: a PHP application asks who owns the
   paths a change touches, as the forge asks it, and no TypeScript
   application asks it.

2. **A component is Rust only where its callers are Rust tools, or where
   the other language has its own.** `facts` and `markdown` serve tools
   that read and change files. `lines` and `xml` are what those tools read
   with, and PHP and TypeScript have readers of XML of their own. `json`
   has twins because a reply from another service is read alike in every
   language; editing a file in place and the canonical form stay Rust's.
   `feed`, `aws`, `signature`, `version`, `hls`, `ci` and `oci`
   have callers in Rust alone. The ports and the edges (`rand`, `port`,
   `egress`, `pace`, `store`, `files`) are shapes of a Rust program, not
   answers; `clock` has twins only as the clock a package reads, and
   `http` only as the values a package reads and checks.

3. **A TypeScript twin that has an engine in Rust hands its work to it,**
   through the module, where the module carries the component; a PHP twin
   answers with its own code, beside the extension's classes. The
   extension carries `redact`, `webhook`, `statement`, `messageformat` and
   `locale`, and the module `redact`, `webhook` and `statement`: in
   TypeScript `messageformat` and `locale` are small and fast on their own,
   and crossing into the module would cost more than the work. Every
   other twin is small in its language, reads text where the application
   is, or spends its time waiting on a network, so it is PHP and
   TypeScript alone. SPEC 2.3 has the table.

4. **A Rust-only component still has vectors,** in `vectors/<component>/`,
   wherever its answers are data. They hold the answers a twin would give,
   so a twin starts from them. `xml` has none: the engines that read XML
   hold its answers in their own.

5. **What gives a Rust-only component twins is a caller.** When an
   application in PHP or TypeScript needs the answer at run time, the
   component gets its twins, and its row in SPEC 2.3.

## Alternatives

**Every component in every language.** It would make the three languages
symmetric. It lost on cost: `facts` alone stands on three parsers that
have no PHP counterpart.

**Twins only through the bindings, with no code of their own.** Every
component would then reach PHP and TypeScript at the price of glue. It
lost on the hosts that cannot load a binding (ADR-0003), and on size: a
Worker would carry a parser of Markdown to read a language tag.

**Decide per request, with no rule.** It lost because the question comes
back with every new component, and the answer should not depend on who
asks.

## Consequences

**A Rust-only component is written as if it had twins:** its errors are
kinds a vector can name, and its vectors are data another language can
read.

**A tool in PHP or TypeScript that needs a Rust-only component** makes the
case for twins, or calls a Rust binary.

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): what a twin is held to
- SPEC 2.2, where each component says which it is, and SPEC 2.3
