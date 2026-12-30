# lunarlight-go

The engines of Lunarlight for Go: one module,
`github.com/nightworksio/lunarlight-go`, with a package for each component,
each over the same engine, which is the Rust crates built as one
WebAssembly module and run by [wazero](https://wazero.io), a runtime
written in Go. A build needs no C toolchain: it builds with
`CGO_ENABLED=0`, and runs wherever Go runs, on every `GOOS` and `GOARCH`.

```sh
go get github.com/nightworksio/lunarlight-go
```

| Package | What it is |
| --- | --- |
| [`secret`](secret/README.md) | A secret's value, which nothing prints, and the withholder. Go's own. |
| [`redact`](redact/README.md) | Credentials and private content taken out of a text, a JSON value or a stream. |
| [`statement`](statement/README.md) | A bank's export read: MT940, CAMT.053, CODA and the rest. |
| [`locale`](locale/README.md) | BCP 47 tags, Accept-Language and the fallbacks between locales. |
| [`messageformat`](messageformat/README.md) | ICU MessageFormat 1 and 2, and the plural rules. |
| [`webhook`](webhook/README.md) | A webhook's delivery verified and signed, and the tokens of a push checked. |
| [`openid`](openid/README.md) | An OpenID Connect ID token checked against the rules you state. |
| [`cloudevents`](cloudevents/README.md) | An event as CloudEvents 1.0 writes one, in JSON, as a batch and over HTTP. |
| [`problem`](problem/README.md) | A problem as its RFC 9457 document, with its declared code, and the waits of a retry. |
| [`doctor`](doctor/README.md) | A doctor's report, rendered as text, JSON, annotations, SARIF and Code Quality. |
| [`cassette`](cassette/README.md) | Cassettes of HTTP exchanges: read, scrubbed, replayed and recorded. |
| [`egress`](egress/README.md) | Where a connection may be made, judged by a policy before it is made. |
| [`trace`](trace/README.md) | Traces, metrics and logs as OpenTelemetry carries them, each text through a redactor. |
| [`http`](http/README.md) | Byte ranges: a `Range` written and read, and a `Content-Range` answered and held to what was asked. |
| [`schedule`](schedule/README.md) | When a cron expression or an interval fires, and whether a quiet window holds, on a zone's wall clock. |
| [`hls`](hls/README.md) | HLS playlists read within limits and written again with their addresses replaced. |
| [`session`](session/README.md) | A cookie session's id drawn and keyed, its standing against its limits, and the cross-site check. |
| [`token`](token/README.md) | Short signed tokens, random tokens and their hashes, one-time codes and TOTP. |
| [`webauthn`](webauthn/README.md) | Passkeys on the server: a registration and a sign-in begun and checked against their ceremony. |

Every answer is the engine's: the answer of the Rust crates, the PHP
extension and the TypeScript packages to the vectors they share, which
each package's tests run. Nothing prints a secret: a `secret.Secret` is
written as `[REDACTED]` by `fmt`, `encoding/json`, `log/slog` and the
rest, and its value is read by `Expose` alone.

## The engine

The module embeds the engine, `internal/native/lunarlight.wasm`, at the
module's version, and a package refuses an engine of another. It is
compiled once, on every core, when a package first calls it, and runs one
call at a time. A handle that holds something of the engine's, such as a
redactor, is freed when the garbage collector finds it unreachable, or at
once by its `Close`.

Every call takes a context. One given up while it waits for the engine is
not made. One given up while the engine works breaks the instance off, and
the next call starts another, as after a fault. Either is an error of kind
`unanswered`, which `errors.Is` the context's error as well.

Its memory grows to 256 MiB at most, and never past it, so one large
untrusted input cannot grow the process toward the 4 GiB the engine could
address. An input past it is a fault, and the next call is answered as
before.

Compiling it takes 0.7 s on four cores and 1.7 on one, whichever packages a
program uses. `engine.Start()` does it ahead, for a server that would rather
wait while it starts than at its first request.

`engine.CacheIn(directory)` keeps what was compiled for the next run, which
reads it in a tenth of a second. What stands in that directory is run, so
one that another user can write is refused, and so is any on Windows, where
that cannot be read: `engine.CacheInUnchecked(directory)` takes it on your
word. [`engine`](engine/engine.go) says what is checked.

One engine for all is the least in all. On those four cores a component by
itself would take 46 ms (`secret`, `problem`) to 285 (`cassette`), and all
twelve apart take 3.6 s on one core where the one takes 1.7, as they share
much. Go cannot pick an engine by the packages a program imports together, so
two of them would mean two engines in one process.

What a component refuses is an error of its own; what no component names
is a `*lunarlight.Error` of kind `request`, `unanswered` or `fault`. A
fault is the engine breaking off, which no input should make it do: the
package answers it, and starts the engine afresh.

Every one of them is a `lunarlight.Refusal`, whose `Kind()` is the name
every language shares, so one handler matches on it for any component;
`lunarlight.KindOf(err)` finds it in a chain of wrapped errors.

A component's error read from the engine's failure unwraps to it, a
`*lunarlight.Error`, whose `Said()` is what the engine's error said in no language: the id of
its message and its arguments, each private one nil, for a caller that
says it in a language of its own. It is nil where the error is said in
words alone.

## Building it here

The engine is built from source and never committed. In this repository,
`just go` builds it, writes it where the module embeds it, and runs every
gate: gofmt, `go vet`, staticcheck, the tests and a build for each `GOOS`
and `GOARCH` (`.github/scripts/go.sh`). It needs the Go that `go.mod`
names in its `toolchain` line and the Rust toolchain the repository pins.

## Versions

The module is published from its own repository,
`github.com/nightworksio/lunarlight-go`, which a release writes with the
engine built from its tag, because a module's files are what its
repository holds and the engine is not in this one.

Its tags are `v<version>` at that repository's root, the version every
component of the release shares; from 2.0.0 on, the module's path ends in
`/v2`, as Go asks of a major version. Nothing is published before 0.1.0.

## Lunarlight

[Lunarlight](../../README.md)'s independent components, for Go. It is
open source under the [MIT licence](../../LICENSE-MIT) or the
[Apache License 2.0](../../LICENSE-APACHE), as you choose.
