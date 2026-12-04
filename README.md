# Lunarlight

**Independent Rust components for secrets, redaction, safe egress, problems,
webhook signatures, bank statements, translated messages, stores, source-code
facts, fakes, recorded fixtures and doctor reports, with the same engines in PHP and TypeScript.**

Take the components you need. Nothing is required and nothing decides how your
application is shaped, the way Symfony's components work. Every core crate
builds for `wasm32`, so the same code runs natively, in Workers and in Spin.

| Layer | Components |
|---|---|
| base | `secret` · `clock` · `rand` |
| values | `http` · `problem` · `locale` |
| engines | `redact` · `webhook` · `statement` · `messageformat` (also in PHP and TS) · `facts` |
| edges | `egress` (+ reqwest, Workers fetch, Spin adapters) · `store` (+ an adapter per backend) |
| proof | `testkit` · `cassette` · `doctor` |

PHP gets one extension, `ext-lunarlight`, plus a pure-PHP Composer package per
component with the same API. TypeScript and Workers get one WebAssembly build
plus a pure-TS package per component. All of them answer the same test vectors.

> **Status: skeleton.** The workspace, its rules and its gates are built, and
> every component is still an empty crate. [SPEC.md](SPEC.md) is the design,
> and [TODO.md](TODO.md) is the work, split per agent.

## Licence

Lunarlight is **source-available** under the
[Hippocratic License 3.0](LICENSE.md). You may read, run and modify it, and the
licence adds ethical-use clauses on top. It is not open source in the OSI
sense; [NOTICE.md](NOTICE.md) explains why.
