# Lunarlight

**Independent Rust components for secrets, redaction, safe egress, problems,
webhook signatures, bank statements, translated messages, stores, source-code
facts, fakes, recorded fixtures and doctor reports, with the same engines in PHP and TypeScript.**

Take the components you need. Nothing is required and nothing decides how your
application is shaped, the way Symfony's components work. Every core crate
builds for `wasm32`, so the same code runs natively, in Workers and in Spin.

| Layer | Components |
|---|---|
| base | `secret` · `clock` · `rand` · `lines` · `glob` · `port` · `shown` |
| values | `http` · `problem` · `locale` · `xml` · `json` · `yaml` · `sse` · `version` · `crypto` (+ an adapter) |
| engines | `redact` · `webhook` · `statement` · `messageformat` · `facts` · `markdown` · `aws` · `feed` · `signature` · `oauth` · `codeowners` · `hls` · `ci` · `oci` · `gateway` |
| edges | `egress` (+ reqwest, Workers fetch, Spin adapters) · `pace` · `store` (+ an adapter per backend) · `files` (+ the host's file system) |
| proof | `testkit` · `cassette` · `doctor` |

A component depends only on components in a lower layer, and a test fails
the build when one does not.

## In PHP and TypeScript

The Rust crate is the engine. PHP gets one extension, `ext-lunarlight`, and
TypeScript and Workers get one WebAssembly module,
`@nightworksio/lunarlight-wasm`, each built with only the components you
pick. Beside them is a Composer package and an npm package per component,
with the same API.

A package hands its work to the extension or the module wherever one is
loaded that carries its component at the package's own version. Where none
is, as on NativePHP mobile or in a Worker that cannot afford the module's
size, the package answers with its own PHP or TypeScript. Both give the
same answers: every implementation runs the same test vectors, and the
vectors run a second time through the binding, inside a count of the calls
into it, so a package that does not hand its work over fails. Code of your
own, in any language, can be held to the same answers without taking a
package: [vectors/README.md](vectors/README.md) is the contract.

| Component | PHP | TypeScript |
|---|---|---|
| `redact` | package, extension | package, module |
| `webhook` | package, extension | package, module |
| `locale` | package, extension | package |
| `statement` | extension | package, module |
| `messageformat` | extension | |
| `secret` · `shown` · `problem` · `cassette` · `doctor` | package | package |

Every other component is Rust only. [SPEC.md](SPEC.md) 2.3 says why each
row is as it is.

> **Status: before 0.1.** Nothing is published. [SPEC.md](SPEC.md) is the
> design, and [TODO.md](TODO.md) says what is built and what is being built.

## Licence

Lunarlight is **source-available** under the
[Hippocratic License 3.0](LICENSE.md). You may read, run and modify it, and the
licence adds ethical-use clauses on top. It is not open source in the OSI
sense; [NOTICE.md](NOTICE.md) explains why.
