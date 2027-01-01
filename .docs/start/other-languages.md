# Lunarlight in WebAssembly, C, Python, Go, Swift and Java

Beside Rust, PHP and TypeScript, the engines reach any host that runs
WebAssembly or calls C. Each answers the shared vectors, so each gives
the Rust crate's answers.

| Language | What you take | What it carries |
|---|---|---|
| JavaScript hosts | `@nightworksio/lunarlight-wasm` | `redact`, `webhook` and `statement`, as one module |
| C, Kotlin | `lunarlight-c` and `lunarlight.h` | the engines as a C ABI |
| Any that speaks WIT | `lunarlight-wit` | every engine of the bridge, as one component for WASI 0.2 |
| Python | `lunarlight-native`, and a typed package per component | `redact`, `webhook`, `openid`, `statement`, `locale`, `messageformat`, `trace`, `cloudevents`, `doctor`, `egress`, `cassette`, `problem`, and `secret` of Python's own |
| Go | `github.com/nightworksio/lunarlight-go` | `redact`, `webhook`, `openid`, `statement`, `locale`, `messageformat`, `problem`, `doctor`, `cassette`, `egress`, `trace`, `cloudevents`, and `secret` of Go's own |
| Swift | `packages/swift`, by SwiftPM | what Go has, `hls`, `http`'s byte ranges and `schedule`, and `secret` of Swift's own |
| Java, Kotlin, Android | `io.nightworks.lunarlight:lunarlight-<component>` | what Go's carries, with `hls`, `http`'s byte ranges and `schedule`, and `secret` of Java's own |

## WebAssembly

`@nightworksio/lunarlight-wasm` is built with `wasm-bindgen`, a feature
per engine, so a Worker carries only what it uses. The TypeScript
packages of those engines hand their work to it where it is loaded.

Each release attaches the default build, every engine, as
`lunarlight-wasm-<tag>.tar.gz`. A build with the engines you name comes
from a clone; it prints where it wrote the module:

```sh
just wasm redact,webhook
```

[bindings/wasm](../../bindings/wasm/README.md) lists each feature and the
size budget each is held to.

## C and Kotlin

`lunarlight-c` is the engines as a C ABI, with the header cbindgen
writes, `lunarlight.h`. What crosses is pointers and lengths, and a
secret crosses as a handle that nothing prints. The same crate builds
for `wasm32-unknown-unknown` with no imports, for a runtime with no host
functions of its own.

```sh
just c write    # writes bindings/c/lunarlight.h again
```

An application or a mobile plugin written in Kotlin reaches the engines
through it. [bindings/c](../../bindings/c/README.md) lists each
feature and what it carries.

## A component, through WIT

`lunarlight-wit` is the engines as a WebAssembly component for
`wasm32-wasip2`. Its world has an interface for each component, so
`wit-bindgen`, `componentize-py`, `jco` and their kin write a typed API of
it, and an application on Spin or wasmCloud is composed with it.

```sh
just wit example
```

builds the component and calls it from Python.
[bindings/wit](../../bindings/wit/README.md) says how a secret and a
question to the host cross.

## Python

`lunarlight-native` is one extension, built with pyo3 against the stable
ABI of Python 3.11, so one wheel serves every Python from 3.11 on. The
packages under `packages/python` are typed layers over it, and
`lunarlight-secret` is Python's own: every way Python shows a value
shows the redaction.

<!-- from: packages/python/secret/tests/test_secrets.py -->

```python
def test_a_log_record_shows_the_redaction(caplog: pytest.LogCaptureFixture) -> None:
    caplog.set_level(logging.INFO)
    for value in every():
        logging.getLogger("secrets").info("sent %s with %r", value, value)
    assert VALUE not in caplog.text
    assert caplog.text.count("[REDACTED") == 2 * len(every())
```

Once 0.1.0 is released, PyPI holds `lunarlight-native` and a package per
component, which brings the extension with it:

```sh
pip install lunarlight-redact
```

Until then, `just python` builds the extension and runs every package's
tests in the uv workspace. See
[bindings/python](../../bindings/python/README.md) and each package's
README, such as [redact](../../packages/python/redact/README.md).

## Go

One module, a package per component, over the engines built as one
WebAssembly module that [wazero](https://wazero.io) runs. It builds with
`CGO_ENABLED=0`, so it runs wherever Go runs. Once 0.1.0 is released:

```sh
go get github.com/nightworksio/lunarlight-go
```

`secret.Secret` is Go's own: `fmt`, `encoding/json` and `log/slog` write
it as `[REDACTED]`, and `Expose` alone reads it. Until 0.1.0,
`just go wasm vectors` builds the engine and runs the tests. See
[packages/go](../../packages/go/README.md).

## Swift

One package for SwiftPM from 6.2 on, a module per component, for iOS 16,
macOS 13 and Linux on x86_64 and aarch64 with glibc 2.26 or later. The engines
are linked as a static library, and an application carries only what the
modules it imports call. Once 0.1.0 is released:

```swift
.package(url: "https://github.com/nightworksio/lunarlight-swift", from: "0.1.0")
```

Until then, build the engine in a clone, which needs Xcode on a Mac, and
depend on the package by its path. On Linux that path links the engine as a
shared library, which the linker has to be told of
([packages/swift](../../packages/swift/README.md)):

```sh
just swift engine
```

```swift
.package(path: "../lunarlight/packages/swift")
```

`Secret` is Swift's own: `print`, `dump`, an interpolation and the debugger
show it as `[REDACTED]`, and `expose()` alone reads it. A module throws the
component's own errors, and awaits what only the application can answer,
such as a name looked up.

## Java, Kotlin and Android

A package per component, for Java 11 and later and for Android from API 29
on. The engines are JVM bytecode in a jar, so there is nothing native to
load or to build for each processor.

Once 0.1.0 is released, they are on Maven Central:

```kotlin
implementation("io.nightworks.lunarlight:lunarlight-redact:0.1.0")
```

Until then, build the packages from a clone into a Maven repository in a
directory:

```sh
just jvm
```

`Secret` is written `[REDACTED]` by whatever prints it, and `expose` alone
reads it. See [packages/jvm](../../packages/jvm/README.md).
