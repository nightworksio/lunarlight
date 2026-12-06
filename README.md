# Lunarlight

**Independent Rust components for secrets, redaction, safe egress, problems,
webhook signatures, bank statements, translated messages, stores, source-code
facts, fakes, recorded fixtures and doctor reports, with the same engines in PHP and TypeScript.**

Take the components you need. Nothing is required and nothing decides how your
application is shaped, the way Symfony's components work. Every core crate
builds for `wasm32`, so the same code runs natively, in Workers and in Spin.

| Layer | Components |
|---|---|
| base | `secret` · `clock` · `rand` · `lines` |
| values | `http` · `problem` · `locale` · `xml` · `json` |
| engines | `redact` · `webhook` · `statement` · `messageformat` (also in PHP and TS) · `facts` · `markdown` |
| edges | `egress` (+ reqwest, Workers fetch, Spin adapters) · `store` (+ an adapter per backend) |
| proof | `testkit` · `cassette` · `doctor` |

PHP gets one extension, `ext-lunarlight`, plus a pure-PHP Composer package per
component with the same API. TypeScript and Workers get one WebAssembly build
plus a pure-TS package per component. All of them answer the same test vectors.

> **Status: before 0.1.** Nothing is published. [SPEC.md](SPEC.md) is the
> design, and [TODO.md](TODO.md) says what is built and what is being built.

## Licence

Lunarlight is **source-available** under the
[Hippocratic License 3.0](LICENSE.md). You may read, run and modify it, and the
licence adds ethical-use clauses on top. It is not open source in the OSI
sense; [NOTICE.md](NOTICE.md) explains why.
