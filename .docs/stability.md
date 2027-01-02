---
section: reference
---

# Stability

What a version promises, which Rust and which platforms are served, and how
each is tested.

## One version for all

Every crate and every package of every language has one version, and a
release puts all of them out together. So a minor release may bring nothing
to the component you take.

It also means one number says what works together. A package that reaches an
engine of another language refuses one of another version, or answers with
its own code. Take every Lunarlight package at the same version.

## What 0.x promises

- **A breaking change raises the minor version**, as 0.1 to 0.2, and is named
  in the changelog of each component it reaches. Anything else raises the
  patch. Cargo, npm and Composer read `0.1` and `^0.1` so; SwiftPM's `from:`
  does not, so name `.upToNextMinor(from:)` there.
- **An answer may change in a minor release.** A redactor that learns a new
  kind of token writes another text, and that is what it is for.
- **A recording keeps its format.** Version 1 of the cassette is frozen, and
  gains only fields a reader may pass over
  ([ADR-0009](adr/0009-the-cassette-format-is-frozen.md)).
- **Some crates show a type of another's**, such as `facts` its parser's
  syntax tree and `markdown` its nodes. A new version of that dependency is a
  breaking change here too.

[The release train](guides/release-train.md) says how the next version is
worked out.

## What a major promises

From 1.0 on, a breaking change raises the major version. The last minor of
the major before then gets every fix for six months more, and not security
fixes alone.

## Rust

The oldest Rust served is 1.98, which each manifest names as its
`rust-version`, so cargo picks a release your toolchain can build. CI builds
the workspace and runs its suite on it, and on the newer toolchain
`rust-toolchain.toml` pins.

The oldest is raised by hand, when the code needs something newer, and only
in a minor release, never in a patch.

## Platforms

| Language | Served | What CI runs there |
|---|---|---|
| Rust | Linux, macOS, Windows, `wasm32-unknown-unknown`, `wasm32-wasip2` | the whole suite on Linux x86_64; on Windows the seven crates whose code differs there; every core crate built for both wasm targets; on macOS only through the PHP extension and the Swift package |
| PHP | 8.4 and 8.5, as the next table says | the suite on Linux x86_64, thread-safe and not, and on macOS arm64 |
| TypeScript | Node 24 or later, browsers, Cloudflare Workers; ES modules alone | the suite on Node 24, the vectors in `workerd` too; no browser |
| Python | 3.11 or later | the suite on Linux x86_64 with 3.13, and the macOS arm64 wheel with 3.11 |
| Go | every platform Go builds for, without cgo | the suite on Linux x86_64, and a build for each `GOOS` and `GOARCH` |
| Swift | iOS 16, macOS 13, Linux with glibc 2.26 or later | the suite on macOS and Linux x86_64, and at a release on Linux aarch64; iOS is built and not run |
| JVM | Java 11 or later, Android from API 29 | the suite on Java 11 and 25 on Linux, and the vectors on Android emulators of API 29, 33 and 35 |

### PHP's archives

PIE installs an archive a release built. There is one for each `yes`, and
none for anything else: PIE does not build Lunarlight from source.

| | PHP 8.4, 8.5 | thread-safe (ZTS) |
|---|---|---|
| Linux x86_64, glibc | yes | yes |
| Linux arm64, glibc | yes | yes |
| macOS arm64 | yes | |
| macOS x86_64 | | |
| Linux with musl, such as Alpine | | |
| Windows | | |

The Linux archives are built on GitHub's `ubuntu-latest`. A system with an
older glibc than that may refuse to load one. Where there is no archive that
loads, `just ext` [builds the extension](../bindings/php/README.md) from a
clone; Windows is not served.

### Python's wheels

`lunarlight-native` has a wheel for manylinux2014 and musllinux 1.2, each on
x86_64 and aarch64, for macOS on arm64 and x86_64, and for Windows on x64.
The packages' tests run with one of the seven, macOS on arm64. The others
are built and not run.

## How it is tested

- **Lines.** A test runs every line of the Rust that is built for Linux, of
  the PHP extension and package, and of the TypeScript, Python, Go and JVM
  packages. CI fails below 100%. Swift's uncovered lines are printed and fail
  nothing. Lines are counted, not branches.
- **Mutants.** A mutant is a fault put into the code to see whether a test
  fails. CI tries those of each change, and each night a seventh of all of
  them, for every language but Swift. One whose tests run out of time twice
  counts as caught in TypeScript. The few that are skipped are named, with
  why, in each `mutants.toml`.
- **Vectors.** One set of cases that every implementation answers alike. A
  language answers those of the components it carries:
  [the README's table](../README.md#every-language-one-version) counts them.
- **Fuzzing.** Each target runs for two minutes every night, from the inputs
  the nights before kept.

None of this is an audit, and nobody outside the project has made one.

## Hosts

The adapters and Moth's hosts are tested in the runtime each platform
publishes, on CI's own machines:

| Platform | What the tests run in |
|---|---|
| Cloudflare Workers | `workerd`, under Miniflare |
| Spin | the `spin` command, and `wasmtime` |
| Fastly Compute | Viceroy |
| AWS Lambda | AWS's runtime interface emulator, and DynamoDB Local |
| Deno | Deno itself |
| Azure Functions | the handler alone, without the Functions host |
| Postgres | a Postgres 17 server |

None of them has run on the platform itself: not on Cloudflare, Fastly, Spin
Cloud, AWS, Azure or Deno Deploy.
