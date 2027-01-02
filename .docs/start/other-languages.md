# Lunarlight in WebAssembly, C, Python, Go, Swift and Java

Beside Rust, PHP and TypeScript, the engines reach any host that runs
WebAssembly or calls C. Each answers the shared vectors, so each gives
the Rust crate's answers.

| Language | What you take |
|---|---|
| WebAssembly, for a JavaScript host | `@nightworksio/lunarlight-wasm` |
| Python | `lunarlight-native`, and a typed package per component |
| Go | `github.com/nightworksio/lunarlight-go` |
| Swift | `github.com/nightworksio/lunarlight-swift`, by SwiftPM |
| Java, Kotlin, Android | `io.nightworks.lunarlight:lunarlight-<component>` |
| C | `lunarlight-c` and `lunarlight.h`, built from a clone |
| Any that speaks WIT | `lunarlight-wit`, one component for WASI 0.2, built from a clone |

Python, Go, Swift and the JVM are early: they carry fewer components than
Rust, PHP and TypeScript, and their API is more likely to change. Every
package has the version of the release, and [Stability](../stability.md)
says which platforms each is tested on.

## What each carries

| Language | Components |
|---|---|
| Python, Go, Swift and the JVM | `cassette` · `cloudevents` · `doctor` · `egress` · `hls` · `http` · `locale` · `messageformat` · `openid` · `problem` · `redact` · `schedule` · `secret` · `statement` · `trace` · `webhook` |
| Python and Go | `session` · `token` · `webauthn` |

`secret` is each language's own, and the others are the engine's. Of `http`
they carry byte ranges alone. The C ABI carries what Python and Go do, and
the WIT component the same but for `secret`, which is a resource of its
world.

## WebAssembly

`@nightworksio/lunarlight-wasm` is one module for a JavaScript host, such as
a Worker, with `redact`, `openid`, `webhook`, `statement`, `webauthn`,
`token` and `session`:

```sh
npm install @nightworksio/lunarlight-wasm
```

The TypeScript package of each of those engines hands its work to the module
where one is loaded, and has to be at the module's version.

Each release attaches the same build as `lunarlight-wasm-<tag>.tar.gz`. A
smaller one, with the engines you name, comes from a clone, and prints where
it wrote the module:

```sh
just wasm redact,webhook
```

[bindings/wasm](../../bindings/wasm/README.md) lists each feature and the
size budget each is held to.

## Python

For Python 3.11 and later. `lunarlight-native` is one extension, built with
pyo3 against Python's stable ABI, and each component is a typed package over
it that brings it along:

```sh
pip install lunarlight-redact lunarlight-secret
```

<!-- from: packages/python/redact/tests/first.py -->

```python
from lunarlight.redact import Redactor
from lunarlight.secret import Secret

password = Secret("hunter2")
print(password)  # [REDACTED]

redactor = Redactor(known=[password])
print(redactor.text("login failed for hunter2"))  # login failed for [REDACTED]
```

[packages/python](../../packages/python) has a README for each package, such
as [redact](../../packages/python/redact/README.md)'s.

## Go

One module, a package per component, over the engines built as one
WebAssembly module that [wazero](https://wazero.io) runs. It builds with
`CGO_ENABLED=0`, so it runs wherever Go runs.

```sh
go get github.com/nightworksio/lunarlight-go
```

<!-- from: packages/go/testdata/first/main.go -->

```go
package main

import (
	"context"
	"fmt"
	"log"

	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

func main() {
	ctx := context.Background()
	password := secret.New("hunter2")
	redactor, err := redact.New(ctx, redact.WithKnown(password))
	if err != nil {
		log.Fatal(err)
	}
	line, err := redactor.Text(ctx, "login failed for hunter2", nil)
	if err != nil {
		log.Fatal(err)
	}
	fmt.Println(line) // login failed for [REDACTED]
}
```

`secret.Secret` is Go's own: `fmt`, `encoding/json` and `log/slog` write it
as `[REDACTED]`, and `Expose` alone reads it. See
[packages/go](../../packages/go/README.md).

## Swift

One package for SwiftPM from 6.2 on, a module per component, for iOS 16,
macOS 13 and Linux on x86_64 and aarch64 with glibc 2.26 or later. The engines
are linked as a static library, and an application carries only what the
modules it imports call.

Name the package, and the product of each component the target uses:

<!-- not run: it takes the package from its own repository, which a release writes -->

```swift
// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "App",
    platforms: [.macOS(.v13)],
    dependencies: [
        .package(url: "https://github.com/nightworksio/lunarlight-swift", .upToNextMinor(from: "0.0.0"))
    ],
    targets: [
        .target(
            name: "App",
            dependencies: [
                .product(name: "LunarlightRedact", package: "lunarlight-swift"),
                .product(name: "LunarlightSecret", package: "lunarlight-swift"),
            ]
        )
    ]
)
```

And in `Sources/App/Scrubber.swift`:

<!-- from: packages/swift/tests/Scrubber.swift -->

```swift
import LunarlightRedact
import LunarlightSecret

/// What a line passes through before it is written to a log.
struct Scrubber {
    private let redactor: Redactor

    init(password: Secret) throws {
        redactor = try Redactor(RedactRules(known: [password]))
    }

    func cleaned(_ line: String) throws -> String {
        // "login failed for hunter2" is "login failed for [REDACTED]"
        try redactor.redact(line).text
    }
}
```

`.upToNextMinor` takes the patches of that version and not the next minor,
which may break something. `Secret` is Swift's own: `print`, `dump`, an
interpolation and the debugger show it as `[REDACTED]`, and `expose()` alone
reads it. See
[packages/swift](../../packages/swift/README.md).

## Java, Kotlin and Android

A package per component, for Java 11 and later and for Android from API 29
on. The engines are JVM bytecode in a jar, so there is nothing native to
load or to build for each processor.

They are not on Maven Central, and a release does not put them there. Build
them from a clone at the release's tag into a Maven repository in a directory,
`packages/jvm/build/repository`:

```sh
just jvm
```

Name that directory as a `maven` repository of your build, and take a package
at the release's version:

```kotlin
implementation("io.nightworks.lunarlight:lunarlight-redact:0.0.0")
```

<!-- from: packages/jvm/vectors/src/test/java/App.java -->

```java
import io.nightworks.lunarlight.redact.Redactor;
import io.nightworks.lunarlight.redact.Rules;
import io.nightworks.lunarlight.secret.Secret;

public final class App {
    public static void main(String[] arguments) {
        Secret password = Secret.of("hunter2");
        try (Redactor redactor = new Redactor(Rules.STANDARD.known(password))) {
            // login failed for [REDACTED]
            System.out.println(redactor.text("login failed for hunter2").text());
        }
    }
}
```

`lunarlight-redact` brings `lunarlight-secret`. Take every Lunarlight package
at one version. `Secret` is written `[REDACTED]` by whatever prints it, and
`expose` alone reads it. See [packages/jvm](../../packages/jvm/README.md).

## C

`lunarlight-c` is the engines as a C ABI, with the header cbindgen writes. It
is published on no registry, and built from a clone as a native library:

```sh
just c native
```

[bindings/c](../../bindings/c/README.md) lists each feature and what it
carries, and says who frees what. Any language that calls C reaches the
engines through it.

## A component, through WIT

`lunarlight-wit` is the engines as a WebAssembly component for
`wasm32-wasip2`. Its world has an interface for each component, so
`wit-bindgen`, `componentize-py`, `jco` and their kin write a typed API of
it, and an application on Spin or wasmCloud is composed with it. It is built
from a clone as well:

```sh
just wit example
```

That builds the component and calls it from Python.
[bindings/wit](../../bindings/wit/README.md) says how a secret and a
question to the host cross.
