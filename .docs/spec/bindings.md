# Lunarlight — specification, the bindings

Part of [SPEC.md](../../SPEC.md), whose section 2.3 holds what is true of
every binding and the table of what each language carries. This is how each
is built, what it holds and what a package over it adds.

## PHP: `bindings/php`

- `ext-lunarlight`, built with `ext-php-rs`. Cargo features pick the
  components compiled in (`secret`, `clock`, `cbor`, `named`, `shown`,
  `backoff`, `glob`, `ip`, `units`, `redact`, `webhook`, `statement`,
  `locale`, `messageformat`, `csv`, `http`, `ident`, `json`, `problem`,
  `sse`, `yaml`, `schedule`, `codegen`, `crypto`, `crypto-rustcrypto`,
  `crawl`, `jsonld`, `merge`, `cloudevents`, `cassette`, `doctor`,
  `codeowners`, `ical`, `config`, `ci`, `token`, `toml`, `webpush`,
  `activitypub`, `gateway`, `mail`, `oauth`) and the parts of one
  (`webhook-sign`), with one per layer (`base`, `values`, `engines`,
  `edges`, `proof`) that turns on the core components of that layer it
  carries; the adapter `crypto-rustcrypto` is in none. The default is all
  of them. PHP ^8.4.
- It is a Cargo workspace of its own, as `fuzz/` is. It builds against a
  PHP with `php-config` and against libclang, and ext-php-rs's build brings
  crates the main `deny.toml` refuses, which its own `deny.toml` names. So
  no command of the main workspace needs PHP. `lunarlight-arch` reads it
  beside the main workspace and holds it to the same rules.
- Every component's classes, and every enum, exception and interface a
  host application names, are under `Lunarlight\<Component>\`, as it
  names, catches and implements them, whichever build runs. Each class
  wraps its crate's own types and takes and gives what the crate's API
  does, in PHP's values: no call is written as JSON for `bridge` to read
  (ADR-0017).
- A refusal a caller constructs in PHP says what the engine says of it:
  the extension makes the crate's own error of it and asks that for the
  words, and holds no copy of them. Each such refusal, constructed or
  thrown, implements `Problem\Explain` where the build carries `problem`,
  as the crate's error explains itself. No engine's error holds a secret.
- A kind of the engine's that no case of PHP's enum names is an `Error`
  that names the failure, never a `ValueError`.
- The extension's `messageformat` classes include `PluralForms`, gettext's
  `Plural-Forms` header, beside the messages. Its counts are decimal
  strings in PHP, held in the 64 bits of a PHP int.
- A limit or an option a binding refuses is named as Rust's `{:?}`
  writes it, and every language quotes it the same way.
- A statement that does not balance is a value, as Rust's `check()` answers
  it, and not an exception.
- Install: `pie install nightworksio/ext-lunarlight`, from the archives a
  release builds for PHP 8.4 and 8.5 on Linux and macOS, and for a
  thread-safe (ZTS) PHP on Linux, each of the default build. A variant is
  built with `just ext redact,webhook` or `just ext engines`, which says
  where it wrote `lunarlight.so`. CI builds the extension and runs its
  vectors and tests through it on Linux and on macOS, and on a thread-safe
  PHP on Linux, for PHP 8.4 and 8.5.
- The extension's suite is PHP's: the vectors of every component it
  carries, answered by its own classes, and its tests. It runs as cargo
  tests, `tests/suite.rs`, with the default build cargo made for it; the
  vectors that take minutes are a test of their own, which a run for each
  mutant leaves out. Its own code is held to every line run and no
  surviving mutant, as a crate is (§4).
- The extension's tests run on tools of their own, under
  `bindings/php/tests`, and load no Composer package of this repository:
  a test fails where a class or a file of one is in reach. Every class the
  extension registers, but its enums and interfaces, is made holding a
  credential wherever it can hold one, and no printer, cast, JSON, trace
  or serialisation of it shows the credential; a class without its row
  fails that test. A plain value is a read-only property, served by a
  getter, and what may hold a credential is behind a method.
- `nightworksio/lunarlight` (`packages/php/lunarlight`) declares what the
  extension registers, a stub for each component, for an analysis and an
  editor, and requires `ext-lunarlight` at its own version. It holds no
  code that runs. A test of the extension holds the stubs to it: each
  class, what it extends and implements, an enum's cases, its public
  properties, and each method's parameters, which may be left out and
  which are a `SensitiveParameter`.
- **NativePHP is not served.** The PHP that NativePHP ships for Linux and
  Windows desktops loads no shared extension, its macOS desktop is not
  supported either, and a phone cannot be assumed to load a custom
  extension. [.docs/nativephp.md](../nativephp.md) has the evidence.

## Instants and lengths of time

How time crosses the bridge, in every binding over it. PHP's extension calls
the crates and hands them its own dates.

- **An instant** is whole milliseconds since the Unix epoch, from
  -377705023201000 to 253402207200999, which is from the year -9999 to the
  year 9999. In JSON it is `{ "milliseconds": n }` and nothing else, in WIT
  the record `instant`, in C an `int64_t`. A bare number is refused as
  `request`, so seconds are never read as milliseconds.
- **A length** is whole seconds, but where its name says another unit, as
  `retry_after_ms` and C's `lunarlight_trace_span_end_ns` do.
- **Each language keeps its own types**: `datetime` with an offset, without
  which Python refuses it, `time.Time`, `Date`, `Instant` and TypeScript's
  `Date`. The package turns them.
- **No time is said by leaving it out**, never by a number that stands for it.

What is finer is cut one way everywhere:

| What | Cut | Past the range |
| --- | --- | --- |
| An instant something is asked at: `now`, `after`, `at`, a clock | toward the past, before 1970 too | refused as `request` |
| An instant something is kept until: `expires`, `until` | up to the next millisecond | the nearest end |
| A `margin` or a time `retained` | up to a whole second | below none is refused |
| `leeway`, `max_age`, `lifetime`, `tolerance` | down to a whole second | as each check says |

The reason is which side is safe. What is kept until a moment is never
forgotten early: a learned secret would be shown, and a delivery let in again.
A leeway or a tolerance that grew would make its check looser.

The values learned and a recorder read a clock of the host's. Where it tells a
time past the range, Go, Swift and the JVM refuse the call. Python and
TypeScript tell the engine that there is no time, as they do of a clock that
fails: no learned value is then let go, and a recording is undated.

A span is begun at an instant and ended by how long it lasted, by the clock it
was begun by, so one shorter than a millisecond keeps its length. One whose
clock was set back lasted for no time.

## C: `bindings/c`

- `lunarlight-c` is the engines the bridge carries as a C ABI, for every
  host that calls a C function, the mobile plugins among them, with
  `secret` as a handle: a value nothing prints, which leaves only through
  `lunarlight_secret_expose`, and which a call that takes a credential is
  lent in a list of handles, a pointer and a count, so no credential
  crosses as text. A feature per component and one per layer, every one by
  default, as the bridge's, and `c.sh` builds a library of the features
  `LUNARLIGHT_C_FEATURES` names, for a language or an application that
  carries fewer, as Go's module does. `c.sh apple` builds it as a static
  library for iOS, its simulator and macOS.
- Input is lent as a pointer and a length; an answer is written through an
  out-parameter, as a buffer the host frees with `lunarlight_buffer_free`,
  which writes 0 over it first, a handle freed with its own `_free`, or a
  failure with the kind every language shares. A panic is caught at the
  boundary and answered as a failure of kind `fault`. A port only the host
  can answer is asked through a task, the bridge's question loop: one
  `LunarlightTask` whatever the operation asks, whose question is read with
  `lunarlight_task_question`, which is taken on with `lunarlight_task_answer`,
  and which a host that gives up frees with `lunarlight_task_free`.
- `bindings/c/lunarlight.h` is what cbindgen writes from the crate, and is
  committed; CI writes it again and fails where the two differ. CI builds
  the crate as a native library, and for `wasm32-unknown-unknown`, where it
  fails a module that imports anything. Miri runs the crate's tests.
- Its vectors are the bridge's own runners, answered through the C ABI:
  each request lent as a C caller lends it and each answer read back from
  what the library handed over.

## WIT: `bindings/wit`

- `lunarlight-wit` is the engines the bridge carries as a WebAssembly
  component for `wasm32-wasip2`, for a host or an application of any
  language that speaks WIT, Spin, wasmCloud and wasmtime among them. Its
  world is the package `nightworksio:lunarlight`, an interface for each
  component, and it imports nothing of the kit's.
- `lunarlight-wit-component` is that component, built: the crate a host
  runs, which exports the world `lunarlight-wit` implements. The code that
  exports it holds `unsafe`, so it is a crate of its own, a rank above the
  glue, with a lint table that keeps every other lint of the workspace's.
- What crosses is typed: a record, a variant for the kinds of a failure,
  and a resource where a value has a life. What a failure is about is held
  by the case of its kind, and every `refusal` has `unanswered`, a fault of
  the component's own, apart from `other`. A `secret` is a resource nothing
  prints, lent as a borrow and read with `expose` alone. A text that is
  JSON itself, an event's data or an issuer's keys, crosses as its text,
  since WIT has no type that holds itself.
- A port only the host can answer is a step: a call answers `done` or
  `asks`, whose resource says what it asks and takes the answer.
- The WIT package has a version of its own, and `world.wit` says what
  breaks it. A test holds the world to the bridge: a module or a function
  of the bridge's with no counterpart fails, unless a list says why.
- Its vectors are the bridge's own runners, built into a component that
  imports the world, composed with this one and run under wasmtime.

## Python: `bindings/python` + `packages/python`

- `lunarlight-native` is the engines the bridge carries as one Python
  extension, built by PyO3 and maturin against the stable ABI of Python
  3.11, so one wheel of a platform serves every Python from 3.11. A feature
  per component and one per layer, every one by default, as the bridge's.
  It holds no `unsafe`; failure crosses as the kind every language shares,
  and a port only the host can answer is asked through a task, the
  bridge's question loop. A credential's value is handed in a list beside
  the request, which names it by its place, and is held as the bridge's
  secret handle from there.
- A package per component, `lunarlight-<component>` (`lunarlight.redact`,
  `lunarlight.webhook`, `lunarlight.statement`, `lunarlight.messageformat`,
  `lunarlight.locale`, `lunarlight.cloudevents`, `lunarlight.doctor`,
  `lunarlight.egress`, `lunarlight.cassette`, `lunarlight.problem`), is the
  component's Python API over the extension: typed (`py.typed`, strict
  mypy), and refusing to load beside an extension of another version.
- `lunarlight-secret` is Python's own: `Secret` and `SecretText`, whose
  `repr`, `str`, `format` and every printer answer the redaction marker,
  which refuse to pickle and leave only through `expose()`, and the
  withholder, which takes credentials out of a text as the crate does.
  A secret holds the hosts it is bound to itself, and asks the extension
  what a list of hosts says and which host a request goes to.
- Each package's tests answer `vectors/<component>/`, and hold its
  constants to the crate's `tables.json`. CI builds the wheels for
  manylinux and musllinux on x86_64 and aarch64, macOS on arm64 and x86_64
  and Windows on x64, and runs the vectors with one of them installed.

## Go: `packages/go`

- One module, `github.com/nightworksio/lunarlight-go`, with a package for
  each of these components (`redact`, `webhook`, `statement`,
  `messageformat`, `locale`, `problem`, `doctor`, `cassette`, `egress`,
  `trace`, `cloudevents`),
  over `lunarlight-c` built for `wasm32-unknown-unknown`, which the module
  embeds and wazero runs. One module, because its packages share one
  engine, one version and one `go get`; a module per component would embed
  the engine once for each. It builds with `CGO_ENABLED=0` on every `GOOS`
  and `GOARCH`. The engine runs one call at a time; a call that asks the
  host lets go of it while the host answers, so an answer may call the
  module again. Every call takes a `context.Context` first, and a host
  callback is handed the context of the call it answers. A call given up
  while it waits is not made; one given up while the engine works breaks
  the engine off, as a fault does, and the next call starts it afresh.
- The engine is built from source by CI, written where the module's
  `go:embed` reads it, and never committed. A package refuses an engine of
  another version than the module's. A handle is freed by the garbage
  collector or by its `Close`; a failure crosses as the kind every
  language shares, and a panic, which traps, is a `fault`, after which the
  engine is started afresh.
- The package `engine` starts it ahead, and keeps its machine code in a
  directory the application names, never one the module picks. What stands
  there is run, so a directory another user can write is refused, or whose
  rights the system does not tell, unless the application vouches for it by a
  call of its own; and a file that is not what its digest says is compiled
  again.
- `secret` is Go's own: `Secret`, `Text` and `Held`, whose `String`,
  `GoString`, `Format`, `MarshalJSON`, `MarshalText` and `LogValue`
  answer the redaction marker, which refuse `encoding/gob` and
  `MarshalBinary`, and leave only through `Expose`; and the withholder,
  which takes credentials out of a text as the crate does. A secret is
  lent to the engine as a handle for the call that uses it. It holds the
  hosts it is bound to itself, and asks the engine what a list of hosts
  says and which host a request goes to.
- Each package's tests answer `vectors/<component>/`, and hold its
  constants to the crate's `tables.json`. CI runs `go vet`, staticcheck,
  the tests and a build for every `GOOS` and `GOARCH`, on the Go
  `go.mod` pins. A release writes the module, with the engine, to its own
  repository, tagged `v<version>`, from 0.1.0.

## Swift: `packages/swift`

- One SwiftPM package with a module for each component, `LunarlightRedact`
  for `redact`, over `lunarlight-c`: on Apple's systems an XCFramework of
  static libraries for iOS 16, its simulator and macOS 13, on Linux the
  shared library cargo builds. An application links what the modules it
  imports call, since the linker leaves out what nothing calls, and CI
  prints what each module adds.
- It is Swift 6 in strict concurrency: a value is `Sendable`, a refusal is
  thrown as the component's own type, and a port, such as a resolver or a
  store, is an `async` closure or a protocol of the caller's. A handle is
  freed by the last reference to it. Every raw pointer is in one file,
  `Lunarlight/Native.swift`, which CI holds the package to.
- `secret` is Swift's own: `Secret` and `SecretText`, whose `description`,
  `debugDescription` and mirror, which `dump` reads, answer the redaction
  marker, and which leave only through `expose()`; and the withholder. A
  secret is lent to the engine as a handle for the call that uses it, and
  asks the engine what a list of hosts says and which host a request goes
  to.
- A module refuses an engine of another version than the package's. Its
  tests answer `vectors/<component>/`, those of byte ranges alone for
  `http`, and hold its constants to the crate's `tables.json`. They run on
  Linux for every change to a component, and under AddressSanitizer on a Mac
  for a change to the package, the C ABI or their build.
- A release writes the package to its own repository, tagged `<version>`, from
  0.1.0. There the engine on Linux is a static library, in the artifact bundle
  SwiftPM takes from 6.2 on, for x86_64 and aarch64 with glibc 2.26 or later.
  That is the oldest glibc Swift 6.2 is released for, and the package's tests
  run there over the very zip that is published (`swift.sh published`).

## JVM: `packages/jvm`

- A package per component, `io.nightworks.lunarlight:lunarlight-<component>`,
  for Java 11 and later, Kotlin and Android from API 29 on: those Go has,
  with `hls`, `http`'s byte ranges and `schedule`. An engine is `lunarlight-c`
  built for `wasm32-unknown-unknown` and compiled to JVM bytecode when the
  jar is built, by Endive, whose runtime is the one dependency that runs.
  Nothing native is loaded.
- There are two engines, since an application carries one whole:
  `engine-phone` holds `hls`, `http`, `schedule` and `secret`, which a phone
  takes, and `engine-full` every other component.
- Any number of threads may call; the engine runs one call at a time. What a
  call lends is wiped and freed whichever way it ends, a zone is freed by
  its `close` or once nothing refers to it, and a trap is a `fault`, after
  which the engine is started afresh.
- Every refusal is the unchecked `LunarlightException`, with the `kind` every
  language shares. Nullability is JSpecify's, which Kotlin reads, and every
  public method refuses a null its signature does not allow.
- A zone is made of the platform's own rules.
- The vectors are answered on Java 11 and 25, and on x86_64 emulators of
  API 29, 33 and 35 (`adapters / jvm`). `gradle/verification-metadata.xml`
  holds the SHA-256 of every file the build takes.
- `release.yml` publishes them to Maven Central, signed, with their sources and
  their documentation, where a release names `maven`, which
  [the train does not](../guides/publishing.md#maven-central-is-held).
  `maven_central.py` holds each to what
  Central asks before it signs one, and Gradle meets no secret.

## TypeScript / Workers: `bindings/wasm` + `packages/ts`

- `@nightworksio/lunarlight-wasm`: `wasm-bindgen`, with a feature per engine
  and one per layer, every engine by default, which is what a release
  attaches and npm holds (`bindings/wasm/npm`), started by importing it. A Worker builds the variant it uses, `just wasm redact`, which
  says where it wrote the module (budget: redact+webhook ≤ 482 000 bytes
  gzipped, checked in CI against the Workers script-size limit). Each build of one
  engine is shown to the packages of the others, and each refuses it. A part
  of an engine is a feature of its own, which a Worker that does not call it
  leaves out: `webhook-id-token`, the Bot Framework's token, and
  `webhook-sign`, the signer, and `openid`, the check of an ID token, is
  an engine of its own. The build of redact and webhook carries none of
  them, and the package answers what a build leaves out with its own code.
- `@nightworksio/lunarlight-<component>`: pure TS, WebCrypto-based for
  `webhook`. It uses the wasm build when it is passed in
  (`await useWasm(import('@nightworksio/lunarlight-wasm'))`) and its own code
  otherwise. The module is the engine; the TS code is for a Worker that
  cannot afford the module's size, and answers the same. `statement`
  reads every format in TS, held by the vectors as every other twin is;
  the module reads the same and sooner.
- A package hands its work only to a module that carries its engine at the
  package's own version, as the module's `versions()` says. A credential's
  value is handed to the module in a list beside the request, which names
  it by its place, and the glue holds it as the bridge's secret handle from
  there. Its vectors run
  a second time through the module, inside a count of every call into it:
  a case that does not reach the module fails, and so does a case that
  reaches a module of another version.
- `@nightworksio/lunarlight-secret` is the TS `Secret`, `SecretBytes` and
  withholder, as `lunarlight-secret` is in Rust and the extension's
  `Lunarlight\Secret\…` in PHP. Every package that takes a key takes
  it as a `Secret`, or a `SecretBytes` where the key is bytes, and every
  key extends `HoldsSecret`. `-bytes` and `-handoff` are internal to the packages: text and
  bytes read as the crates read them, and how a package takes the module
  and reads what it throws.
- For a Workers application: one vendor catalogue in place of signature code
  per integration, the `cassette` reader for its tests, the `doctor` report,
  and `problem` for its error answers.
