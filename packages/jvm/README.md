# lunarlight for the JVM

The engines of Lunarlight for Java 11 and later, Kotlin and Android: a
package per component. The engine is the Rust
crates built as a WebAssembly module, which
[Endive](https://github.com/bytecodealliance/endive) compiles to JVM bytecode
when the jar is built. So a jar holds nothing native, and an application
builds for no processor in particular.

| Package | What it is |
| --- | --- |
| `lunarlight-cassette` | HTTP exchanges recorded through the application's client, scrubbed, and played back to a test. |
| `lunarlight-cloudevents` | CloudEvents read from a request or a document, and written as one. |
| `lunarlight-doctor` | A report of checks, written for a terminal, a CI job or a scanner. |
| `lunarlight-egress` | Whether a connection or a handshake may be made to an address. |
| `lunarlight-hls` | An HLS playlist read within limits, every address in it resolved, and written again with some replaced. |
| `lunarlight-http` | Byte ranges: a `Range` written and read, a server's answer to one, and what came back held to what was asked. |
| `lunarlight-locale` | Language tags, and which of those there are fits what is asked for. |
| `lunarlight-messageformat` | Messages of ICU and MessageFormat 2, plural rules, and gettext's plural forms. |
| `lunarlight-openid` | OpenID Connect ID tokens checked against the rules you state. |
| `lunarlight-problem` | Problems of a declared code as RFC 9457 writes them, and how long to wait before a retry. |
| `lunarlight-redact` | Credentials taken out of texts, values and streams. |
| `lunarlight-schedule` | When a cron expression or an interval fires, and whether a quiet window holds, on the wall clock of a zone. |
| `lunarlight-secret` | A credential that nothing prints, a text or a header that carries one, and where it may go. |
| `lunarlight-statement` | Bank statements of CAMT, MT940, CODA, PayPal and CSV in one shape. |
| `lunarlight-trace` | Spans, metrics and log records, written for an OpenTelemetry collector. |
| `lunarlight-webhook` | Deliveries of webhooks verified and signed, and the tokens of a push and of the Bot Framework checked. |

Their group is `io.nightworks.lunarlight`. Take every package at one version,
since they share an engine: a package handed an engine of another version
refuses each of its calls as a `fault`.

There are two engines. `hls`, `http`, `schedule` and `secret` are over a
small one, so a phone that takes those carries no more, and the others are
over one that holds every component.

They are not on Maven Central. `just jvm` writes them into `build/repository`, a
Maven repository in a directory, which a build names as one of its own:

```kotlin
implementation("io.nightworks.lunarlight:lunarlight-redact:0.0.0")
```

Each takes `lunarlight-platform` at its own version, which holds every
package and engine to that version, so Gradle moves them all to the newest
one taken. A Maven build imports it as a BOM for the same.

## Playlists

```kotlin
val signed = SecretText.of("https://media.example/main.m3u8?sig=").and(Secret.of(signature))
val playlist = Playlist.read(bytes, ReadOptions.NONE.address(signed))
val offline = playlist.rewrite { address -> local[address.resolved()]?.let { SecretText.of(it) } }
```

An address that is replaced by `null` is kept as it is written, byte for
byte. A new one that would not read back as itself is refused.

## Byte ranges

```java
String asked = Ranges.write(ByteRange.from(written));
// Send it as Range, then hold the answer to it before a byte is appended.
ContentRange part = Ranges.received(asked, response.code(), response.header("Content-Range"));
```

`null` is the whole, from its first byte, so what is there already is
written over. An answer that is not what was asked for is refused.

## A header in a log

```java
SecretHeader sent = SecretHeader.of("Authorization", SecretText.of("Bearer " + token));
log.info("sent {}", sent); // Authorization: Bearer [REDACTED]
```

A name that says its value is a credential withholds it, though it was
given as plain text, and a URL loses its login and its query. Show the
headers of one request together with `SecretHeader.shown`.

## Schedules

```java
try (Zone zone = Zone.of(ZoneId.systemDefault())) {
    Instant next = zone.fires("30 2 * * *", Instant.now(), 1).get(0);
    boolean quiet = zone.isQuiet("22:00-07:00", Instant.now());
}
```

The zone is the platform's own, so the package carries no time zone
database, and its rules are those of the device's last update. A caller
that has the database's file of a zone hands it to `Zone.ofFile`.

```java
Instant next = Interval.ofMinutes(90).next(Instant.now());
```

An interval is counted from 1970 in UTC, so each process names the same
instants. It says what a cron expression cannot, whose steps start over each
hour, and needs no zone.

## A recording for a test

```java
Client client = new Recorder(request -> send(request), Recording.STANDARD);
```

A `Recorder`, a `Replay` and the application's own client are each a
`Client`, so code under test is handed any of the three. What a client
throws is recorded as the way the request went unanswered, and is thrown on.

## Traces

```java
try (Span span = tracer.begin("GET /orders", SpanKind.SERVER, tracer.carriedOn(headers))) {
    span.set(Attributes.NONE.with("orders", orders.size()));
}
```

A span ends as its block does. Nothing is sent by itself: `flush` sends
what is held through the application's client.

## What holds everywhere

- **Instants.** An instant is a `java.time.Instant`, of which the engine holds
  whole milliseconds from the year -9999 to the year 9999. What is finer is
  cut: an instant something is asked at toward the past, and one something is
  kept until to the next millisecond. Asking at one past either end is refused
  as `request`; what is kept until one is kept until that end.
- **Errors.** What a component refuses is a `LunarlightException`, unchecked,
  whose `kind()` is the word every language has for it, and whose `said()`
  is what the engine's error said in no language: its message's `id` and
  its `arguments`, each private one `null`, or `null` where it is said in
  words alone. `fault` is the engine breaking off, which no input should
  make it do: the next call starts another.

  What is made of what the package holds, such as a `Zone`, a `Redactor` or
  a `Gate`, is made again in it. What the engine changed since, such as a
  `Learned`, a `RedactingStream`, a `Recorder`, a `Replay`, a `Cassette` or
  a `Span`, is lost: each later call is a `fault`, and the application makes
  it again.
- **Null.** Nothing is null where it is not said to be, in JSpecify's
  annotations, which Kotlin reads as its own types. Every public method
  refuses one that is not allowed with a `NullPointerException` that names
  the parameter, so a check whose value went missing is never left out.
- **Threads.** Any number may call. The engine runs one call at a time, so a
  call waits for another's work and for nothing else. An interrupt is left
  for the caller, and stops no call halfway.
- **Secrets.** `toString` of a `Secret` is `[REDACTED]`, and neither it nor a
  text that carries one is `Serializable`. `expose` and `exposeText` read the
  value. It crosses to the engine as bytes that are wiped after the call; the
  array a `Secret` holds, and any `String`, last until they are collected.
- **Modules.** Each jar is an automatic module that its manifest names, and
  no package is in two jars, so they start on the module path as on the class
  path. CI starts them there and calls each engine.
- **Memory.** The engine's memory grows to what its largest document takes
  and does not shrink while it lasts. It keeps at most 256 MiB, as in Go: an
  input longer than that leaves is refused as a `fault`, and an engine grown
  past it is ended after its call once nothing made in it is still reached.
  A document the process has no room for is refused as a `fault`, and that
  engine's memory is given back.

## Android

The packages are for API 29 and later. On API 28 the runtime's own JIT
compiles a function of the engine wrong once it has run for a while, and
the engine then answers wrong: a compiler that does that to one function may
do it to another, so there is no way around it to rely on. A jar cannot say so
to a build, so on an older one every call that needs the engine is refused
as a `fault`.

The build refuses a class or a method API 29 has not, in the packages and in
what they take. CI compiles them with `d8`, as an application's build does,
and answers the vectors on emulators of API 29, 33 and 35, in rounds, as
Android compiles what has run for a while.

An application shrunk with R8, in full mode, needs no rule for them: CI
answers the vectors so on API 35. Those emulators are x86_64. A phone's arm64
and a device of another maker are not proven there.

A call a day is made of takes, on an emulator of API 29 and of 35, once the
runtime has compiled what it runs:

| Call | API 29 | API 35 |
|---|---|---|
| a playlist of 5 KB read | 8 ms | 7 ms |
| a playlist of 50 KB read | 79 ms | 63 ms |
| a line of 200 bytes redacted | 0.8 ms | 0.8 ms |
| a webhook of 10 KB verified | 0.9 ms | 0.4 ms |
| a range header, a schedule's next time or a problem | 0.3 ms | 0.1 ms |

The first call of a process starts an engine, and takes up to half a second.
Make that one, and any with a large document, off the main thread.

An application has a heap of 192 MiB unless it asks for more. The phones'
engine takes 1.3 MiB of it at rest and the full one 2.5. A playlist of 1 MB,
or as much JSON of small objects, grows its engine to 48 MiB, and 1 MB of
plain text to 9. There is no room for 4 MB of such JSON, or for 16 MB of
text, which is a `fault`.

[ADR-0016](../../.docs/adr/0016-the-jvm-runs-the-engines-as-bytecode.md) says
why the engine is bytecode and no native library, with the measure of both.
For Java servers: Endive can split the largest methods of it, which halves
the time of a playlist on Java 11 and 25. It calls that experimental, so it
is off.

An application carries an engine whole, whichever of its components it
uses. `just jvm package` says how large each jar is.

## Building it here

`just jvm` builds the engine and the packages, and answers the vectors on
Java 11 and on Java 25 (`.github/scripts/jvm.sh`). The engine is built from
source and never committed.

Gradle is fetched by its wrapper, held to a hash, and so is every file the
build takes, in `gradle/verification-metadata.xml`. `just jvm verification`
writes that again once a version in `gradle/libs.versions.toml` changes. It
writes whatever Maven Central serves at that moment, so its diff is read.

## Licence

`MIT OR Apache-2.0`. Each jar holds both texts, and an engine's the notices of
the crates in it, as `META-INF/NOTICE-THIRD-PARTY.txt`. The runtime an application takes beside the packages,
Endive's, is Apache-2.0, and so is JSpecify.
