# ADR-0016: The JVM and Android run the engines as bytecode, and load nothing native

**Status:** Accepted
**Date:** 2026-12-27

## Context

The packages of the JVM answer with the Rust engines, on servers and on
Android. There are two ways to them. The C ABI built for
`wasm32-unknown-unknown` can be compiled to JVM bytecode when a jar is
built, by Endive. Or the C ABI can be built as a native library for each
system and processor, and called through JNI.

Both were measured, on 2026-12-27. The jar's calls are on x86_64 emulators,
once the runtime has compiled what it runs. The native ones are the
bridge's own call with the JSON it answers, on Linux, without the crossing
of JNI and without Java reading that JSON, so the real gap is smaller.

| Call | Jar on API 29 | On 33 | On 35 | Native |
|---|---|---|---|---|
| a playlist of 5 KB read | 7.6 ms | 6.1 ms | 6.8 ms | 0.22 ms |
| a playlist of 50 KB read | 79 ms | 59 ms | 63 ms | 2.5 ms |
| a line of 200 bytes redacted | 0.83 ms | 0.81 ms | 0.78 ms | 0.02 ms |

What each adds to a package, compressed, in megabytes:

| Engine | arm64 | armv7 | x86_64 | Jar, for every processor |
|---|---|---|---|---|
| the phones' | 0.62 | 0.55 | 0.64 | 0.54 |
| the full one | 3.3 | 2.9 | 3.6 | 3.3 |

## Decision

1. **The engines are bytecode in a jar**, on servers and on Android alike.
   What an application asks each day takes under 10 ms, but for a large
   playlist, which is read off the main thread.

2. **No native library is built for Android.** It would be faster, and it
   would ask for:
   - the NDK, a build for each processor and an AAR beside the jars;
   - glue that holds `unsafe`, in a third crate that may;
   - a second engine to prove, since a server would keep the jar;
   - an answer to a panic, which can end a process from native code and is a
     `fault` from the jar, after which the next call starts another engine.

3. **Android is taken from API 29 on.** The JIT of Android 9 compiles a
   function of the engine wrong once it has run for a while, and an engine
   refuses to start there. A native library would not meet that compiler.

4. **Endive's splitting of large methods is off.** It halves the time of a
   playlist on Java 11 and 25, changes nothing on Android, and Endive calls it
   experimental.

## Consequences

- One jar for every system, with nothing to load, sign or align for one.
- A large document is slow: 1 MB of text takes seconds to redact on Android.
- The choice is made again if an application needs large documents fast on a
  phone, or if API 28 has to be taken.

## Alternatives considered

**Interpreting the module.** Endive's interpreter needs no compiler and is
right on API 28 too. It is slower than the bytecode, and it holds the whole
module: in the ordinary heap of an application its process ended on API 33
and 35.

**A smaller module, with `opt-level` `s`.** Playlists took some 1.7
times as long on Android, for a full engine a tenth smaller.
