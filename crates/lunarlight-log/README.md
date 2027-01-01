# lunarlight-log

Layer 1, values: a program's log lines, each part passed through a
redactor before it is kept, written for a person as words or for a
machine as JSON lines.

A line of a log is the text most often copied out of a program: into a
ticket, a chat, a collector kept for a year. So nothing reaches one that
has not passed a redactor, and what is too long or wrongly named is left
out and said to be, never written as it came.

- A `Line` follows OpenTelemetry's model of a log record: a `Level`,
  a text, a time, the id of the work it was written of, the span it
  was written in, and `field`s for a machine, each a value of the
  kinds of an attribute under a name its semantic conventions would
  write.
- A `Scribe` makes each line of what it is `Told`, through the
  program's redactor: any `lunarlight_trace::Scrub`, such as
  `lunarlight-redact`'s `Redactor`. Its text, its id and each field pass
  through it, a field as the member of an object, so that a name of a
  credential's takes its value whole. Only then is each held to
  `MOST_LOG_TEXT` and the line to `MOST_LOG_FIELDS`, as a credential
  cut short is one no rule knows.
- The program writes its own fields and the line's notes under a
  namespace of its own, which no field it is handed may take: the line
  names a field it refused in `<namespace>.log.refused`, how many it
  dropped in `<namespace>.log.dropped`, and what it cut in
  `<namespace>.log.cut`.
- `LogLines` writes each line in a `LogForm` to any output, the
  process's standard error among them: as text for a person, every
  character that would begin a line or hide a part of one written as
  its escape, or as one object of JSON on a line, which a platform's
  log reads. Any `Log` takes lines, and a function of a line is one.
- `AtLeast` hands a sink the lines of a level and those above it. A
  `Level` and a `LogForm` are each found by the name a setting
  writes, by `named`.

```rust
use lunarlight_log::{Level, LogForm, Scribe, Told, field};
use lunarlight_testkit::FakeScrub;

// A program hands its own redactor; a test's stands in for it here.
let scribe = Scribe::new(FakeScrub::shipped(), "shop");
let fields = [field("order.id", "o-17"), field("order.lines", 3)];
let told = Told::new(Level::Info, "paid with password=hunter2").with(&fields);
let line = scribe.line(&told);
assert_eq!(
    line.written(LogForm::Text),
    "info paid with password=[REDACTED] order.id=o-17 order.lines=3"
);
assert_eq!(
    line.written(LogForm::Json),
    concat!(
        r#"{"level":"INFO","message":"paid with password=[REDACTED]","#,
        r#""attributes":{"order.id":"o-17","order.lines":3}}"#,
    )
);
```

What a line is told shows its level alone, and a scribe its namespace
alone, as neither has passed a redactor. The crate has no twin and no
vectors: another language writes its log through its own library, and
`lunarlight-trace` carries a record to a collector in every language.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
