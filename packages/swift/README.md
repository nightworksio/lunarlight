# Lunarlight for Swift

The engines of Lunarlight for iOS 16, macOS 13 and Linux: one package for
SwiftPM, with a module for each component, over the Rust crates built as a C
library. It takes SwiftPM 6.2 or later. Name the package, and the product of
each module a target uses:

```swift
.package(url: "https://github.com/nightworksio/lunarlight-swift", .upToNextMinor(from: "0.0.0"))
```

```swift
.product(name: "LunarlightRedact", package: "lunarlight-swift")
```

| Module | What it is |
| --- | --- |
| [`LunarlightSecret`](secret/README.md) | A secret's value, which nothing prints, and the withholder. Swift's own. |
| [`LunarlightRedact`](redact/README.md) | Credentials and private content taken out of a text, a JSON value or a stream. |
| [`LunarlightHLS`](hls/README.md) | An HLS playlist read, and every address in it resolved and replaced. |
| [`LunarlightHTTP`](http/README.md) | Byte ranges: a part of a file asked for, and the answer held to it. |
| [`LunarlightSchedule`](schedule/README.md) | When a cron expression or an interval fires, and whether quiet hours hold. |
| [`LunarlightStatement`](statement/README.md) | A bank's export read: MT940, CAMT.053, CODA and the rest. |
| [`LunarlightLocale`](locale/README.md) | BCP 47 tags, Accept-Language and the fallbacks between locales. |
| [`LunarlightMessageFormat`](messageformat/README.md) | ICU MessageFormat 1 and 2, and the plural rules. |
| [`LunarlightWebhook`](webhook/README.md) | A webhook's delivery verified and signed, and the tokens of a push checked. |
| [`LunarlightOpenID`](openid/README.md) | An OpenID Connect ID token checked against the rules you state. |
| [`LunarlightCloudEvents`](cloudevents/README.md) | An event as CloudEvents 1.0 writes one, in JSON, as a batch and over HTTP. |
| [`LunarlightProblem`](problem/README.md) | A problem as its RFC 9457 document, and the waits of a retry. |
| [`LunarlightDoctor`](doctor/README.md) | A doctor's report, rendered for a person, a pull request and a scanner. |
| [`LunarlightCassette`](cassette/README.md) | HTTP exchanges read, scrubbed, replayed and recorded. |
| [`LunarlightEgress`](egress/README.md) | Where a connection may be made, judged before it is made. |
| [`LunarlightTrace`](trace/README.md) | Traces, metrics and logs as OpenTelemetry carries them. |

Every answer is the engine's: the answer of the Rust crates and of every
other language's package to the vectors they share, which the tests run.

## Secrets

Nothing prints a secret: a `Secret` is shown as `[REDACTED]` by `print`,
`dump`, an interpolation and a debugger's `po`, and its value is read by
`expose()` alone. A debugger that reads the memory itself, as LLDB's `v`
does, may show one.

The bytes a secret crosses into the engine as are written over with zeros
once the engine has them. The engine's own buffer of an answer is written
over as it is freed, and so is the copy a JSON answer is read from; other
bytes it answers are not.

A `String` of Swift's cannot be written over, so the value a `Secret`
holds, and any text `expose()` gives, stay in memory until the system
takes it for something else.

## What an application carries

An application links what the modules it imports call, and the linker leaves
out the rest of the engine: one that reads playlists and byte ranges carries
no reader of bank statements, and the database of time zones comes only with
a zone that is asked for by name.

That holds as far as the application's own link settings let it: where they
keep every public symbol, what a module's public calls reach stays in,
whether the application makes them or not.

`just swift engine sizes` prints what each module adds to an application on
an iPhone, as CI does in its summary.

## How it behaves

The package is Swift 6 in strict concurrency. What a call answers is a
value, and what holds something of the engine's, such as a redactor, is
`Sendable` and freed with its last copy.

What a component refuses is thrown as an error of its own, whose `kind`
every language shares. What no component names is an `EngineError` of kind
`request`, `unanswered` or `fault`; a fault is the engine breaking off or
answering what cannot be read, which no input should make it do. An answer
that cannot be read is always thrown, and never taken for none.

Every `Refusal` has `said`, what its error said in no language: its
message's `id` and its `arguments`, each private one `null`, or `nil` where
it is said in words alone. A module's error keeps the engine's.

An instant is a `Date`, of which the engine holds whole milliseconds from the
year -9999 to the year 9999. What is finer is cut: an instant something is
asked at toward the past, and one something is kept until, such as when a
secret expires, to the next millisecond. Asking at an instant past either end
is refused as `request`; what is kept until one is kept until that end.

What the engine names, such as the rules of a report, is a `ByName`: a
dictionary that tells two names apart by their bytes, where Swift's holds two
spellings of one accented letter to be the same.

What only the application can answer, a name looked up, a request sent, a
delivery remembered, is an `async` closure or a protocol of yours, and is
awaited.

## The engine

On Apple's systems it is `CLunarlight.xcframework`, a static library for
iOS, its simulator and macOS. On Linux it is `CLunarlight.artifactbundle`, a
static library too, for x86_64 and aarch64. SwiftPM fetches the one of the
system it builds on, and holds it to the checksum the package names. A module
refuses an engine of another version than its own.

Linux means one with glibc 2.26 or later: Amazon Linux 2 has the oldest that
Swift 6.2 is released for, and the package's tests run there before a release.
A static library names no version of glibc, so an application needs the one it
is itself built on. A system with musl, such as Alpine or Swift's static Linux
SDK, is not served, and a Mac does not build for Linux.

## Building it here

In Lunarlight's own repository the engine on Linux is a shared library,
`liblunarlight_c.so`, which SwiftPM links through a system library target. A
build there is told where it lies by `-Xlinker -L<directory>`.

The engine is built from source and never committed. In that repository,
`just swift` builds it and runs every gate (`.github/scripts/swift.sh`): the
format, the tests with every vector, the build for iOS, and the sizes. A Mac
needs Xcode; Linux needs Swift 6.3, or Docker for
`just swift container fmt vectors`.

Every raw pointer is in `Lunarlight/Native.swift`, and a gate holds the
package to that.

## Lunarlight

[Lunarlight](../../README.md)'s independent components, for Swift, under
`MIT OR Apache-2.0`.
