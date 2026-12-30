---
section: how
---

# Lunarlight in every language

The Rust crate is the engine. Every other language reaches the same engine,
or a twin of it held to the same answers. [components.md](components.md)
says which language carries which component.

## What each language gets

| Language | What it takes | What it is |
|---|---|---|
| Rust | a crate per component, or `lunarlight` for all of them | the engines themselves |
| PHP | `ext-lunarlight` | one extension whose classes are the API |
| PHP, for tools | `nightworksio/lunarlight` on Composer | declares the extension's classes for an analysis and an editor, and requires the extension at its own version |
| TypeScript, Workers | `@nightworksio/lunarlight-wasm` | one WebAssembly module carrying every component it holds by default |
| TypeScript | `@nightworksio/lunarlight-<component>` on npm | a package per component, with the module's API |
| C, Kotlin | `lunarlight-c` | the engines as a C ABI, with its header `lunarlight.h`, and a secret as a handle |
| Python | `lunarlight-native`, and a typed package per component | one extension of the engines |
| Any that speaks WIT | `lunarlight-wit` | the engines as a WebAssembly component, typed by a WIT world |
| Go | `github.com/nightworksio/lunarlight-go` | a package for each component its engine carries |
| Swift | `github.com/nightworksio/lunarlight-swift`, by SwiftPM | a module for each component, over the C ABI |
| Java, Kotlin, Android | `io.nightworks.lunarlight:lunarlight-<component>` | a package per component, over the engines as JVM bytecode |

Any language that calls C gets `lunarlight-c`, a mobile plugin's Kotlin
among them.

Python has a package of every component the bridge carries:
`lunarlight-redact`, `lunarlight-openid`,
`lunarlight-webhook`, `lunarlight-statement`,
`lunarlight-messageformat`,
`lunarlight-locale`, `lunarlight-trace`,
`lunarlight-cloudevents`,
`lunarlight-doctor`, `lunarlight-egress`,
`lunarlight-cassette`, `lunarlight-problem`, `lunarlight-hls`,
`lunarlight-http`, `lunarlight-schedule`, `lunarlight-session`,
`lunarlight-token` and
`lunarlight-webauthn`. Beside them is
`lunarlight-secret`, a secret of Python's own that nothing prints.

Go's module runs the engines' WebAssembly build, which the module embeds
and wazero runs. It has a package of every component the bridge carries,
builds without cgo on every platform Go does, and its `secret` package is
Go's own.

Swift's package links the C ABI as an XCFramework on iOS and macOS, and as
a static library on Linux, on x86_64 and aarch64 with glibc 2.26 or later. It has a module of each
component Go has a package of but `session`, `token` and `webauthn`, and an
application links only what the modules it imports call.

The JVM's packages run the same build compiled to JVM bytecode, so a jar
holds nothing native. [packages/jvm](../packages/jvm/README.md) says which
components there are and what holds on Android.

## PHP: the extension alone

In PHP the extension is the one implementation. A host that cannot load
it, as shared hosting or NativePHP, is not served;
[nativephp.md](nativephp.md) says why for each of NativePHP's hosts.

A build of the extension without a component registers none of its
classes. [bindings/php](../bindings/php/README.md) says how it is built
and installed.

## TypeScript: the module, or the package's own code

A TypeScript package hands its work to the module wherever one is loaded
that carries its component at the package's own version.

Where none is, the package answers with its own TypeScript. That is the
case in a Worker that cannot afford the module's size.

A package's vectors run a second time through the module, inside a count
of the calls into it. A package that does not hand its work over fails.

## One answer, held by the vectors

Every implementation runs the same test vectors and gives the same
answers. [ADR-0003](adr/0003-one-answer-in-three-languages.md) says why.

Code of your own, in any language, can be held to the same answers
without taking a package: [vectors/README.md](../vectors/README.md) is the
contract.
