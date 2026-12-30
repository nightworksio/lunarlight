# Lunarlight — specification, Moth's logs

Part of [Moth's specification](moth.md), which says what an application
is made of; this part says what a line of its log holds, what is left out
of one, and where each host writes it.

A line follows OpenTelemetry's
[log data model](https://opentelemetry.io/docs/specs/otel/logs/data-model/):
a text, a severity, a time, attributes, and the trace and the span it was
written in. Its text is for a person, and a machine reads the rest.

A line, its fields, its bounds and the forms it is written in are those
of [`lunarlight-log`](l1.md#l1-lunarlight-log-rust-only), which any
program writes its lines with. Moth's namespace there is `moth`.

## A line

- **Its text and its level.** `logger.info("sent")` writes one, at
  `debug`, `info`, `warning` or `error`, which are the severities `DEBUG`,
  `INFO`, `WARN` and `ERROR` of the model.
- **Its fields.** `Logger::with` gives a logger whose every line says the
  fields it is handed, each made by `field(name, value)`. A value is a
  text, a whole number, a double, a bool, or a list of one of these, the
  kinds of a primitive attribute. A field of a name the line has takes that
  one's place.
- **Its request.** The request's id, as `moth.request.id`.
- **Its trace.** `Watching::context` answers the span a watch follows a
  request or a job with, as `moth-otel`'s tracer does, and each line that
  is logged of it is in the span of the first watch that answers one.
- **Its time.** Each host times lines by its clock, with `App::clock`. An
  application given none, as in a test, writes lines of no time.

## A field's name

A name is a `&'static str`, part of the program and never a request's to
choose. It is written as OpenTelemetry's
[naming](https://opentelemetry.io/docs/specs/semconv/general/naming/)
writes an attribute's: `a` to `z`, `0` to `9`, `_`, and a `.` between
namespaces, a letter first, a letter or a digit last, no two of `_` and `.`
together, and 128 bytes at most.

Two namespaces are no application's: `otel`, which OpenTelemetry keeps for
itself, and `moth`, which Moth writes its own fields under. A convention's
own name is an application's to use for what it means.

## What is left out, and said to be

Each part of a line passes the application's redactor before a sink sees
it: its text, its id, and each field as the member of an object, so that a
name of a credential's takes its value whole. Only then is it held to a
bound, as a credential cut short is one no rule knows.

| What | Bound | What the line says of it |
|---|---|---|
| a field whose name is none, or is reserved | | its name, in `moth.log.refused` |
| fields past the most | 64 | how many, in `moth.log.dropped` |
| a text, a field's or the line's | 4096 bytes, at a character's edge | its name in `moth.log.cut`, the line's text as `moth.log.message` |
| a list | its first values that take 4096 bytes together, a text its bytes and one, another value eight | the same |

## What Moth says itself

| Line | Fields |
|---|---|
| a request and its answer | `http.request.method`, with `http.request.method_original` where the conventions do not name it; `http.route`, where a route answered it; `http.response.status_code`; `error.type`, its status, where it is a `5xx`; `moth.request.duration`, in seconds |
| a refusal, a problem | `error.type`, the refusal's kind or the problem's code |
| a job | `moth.job.name`; `exception.message` where it failed |

The names under `http`, `error` and `exception` are those of the semantic
conventions for HTTP and for exceptions. Those have no attribute for how
long a request took, so its name is Moth's. A request's path is no field:
it may hold a credential that no rule knows. An application makes
`exception.message` of an error of its own with `exception(&error)`.

## How it is written

- **For a person**, `LogForm::Text`: the level, the id, the text, and each
  field the text does not say as `name=value`, quoted as JSON quotes a
  text where it is empty or holds a space, a quote or a `=`; then
  `trace_id` and `span_id`. A control character and one that shows as
  nothing are written as their escapes, so no text begins a line of its
  own.
- **For a machine**, `LogForm::Json`: one object on one line, as
  [JSON Lines](https://jsonlines.org) has it, of `timestamp` in RFC 3339,
  `level`, `message`, `trace_id`, `span_id`, `trace_flags` and
  `attributes`. The three of the trace are named as OpenTelemetry's
  [Trace Context in non-OTLP Log Formats](https://opentelemetry.io/docs/specs/otel/compatibility/logging_trace_context/)
  names them. The fields stand in `attributes`, so none takes the place of
  a member of the line's own.
- **Over OTLP**, by `moth-otel`'s `App::recorded`: a record of the model,
  through `trace`'s `Logger`, sent as spans are once the application has
  answered.

## Where it goes

The application hands `App::log` each sink, and a line goes to every one.
With none it is written nowhere.

A sink never holds a request up. One that sends lines elsewhere, or to an
output that may be slow, keeps them in a queue of a bounded length; a line
that comes while the queue is full is lost, and the sink says how many
were.

| Host | Sink | What it writes | A line it loses |
|---|---|---|---|
| a native process | `Queued` | the form it is given, on a thread of its own | the newest, past 4096 or 8 MiB that wait, counted in a line once its output takes one again |
| Cloudflare Workers | `Console` | an object to the console, whose fields Workers Logs indexes | none: the console keeps what an event writes |
| Spin | `Host::log` | JSON lines to the standard error | one that cannot be written |
| AWS Lambda | `Host::log` | JSON lines to the standard error, whose `level` and `timestamp` Lambda filters by | one that cannot be written |
| Fastly Compute | `LogLines` | text to the standard error, which the log tail shows a person | one that cannot be written |
| any | `App::recorded` | records over OTLP | the newest, past `trace`'s limits of 2048 and 8 MiB that wait, or one that the collector did not take, each in the logger's counts |

Spin, Lambda and Fastly hand a component's standard error to the platform,
which takes a line at once, and may stop the component once it has
answered. So their sinks write each line as it is logged, and keep none.
A host's own lines are written in the form its sink writes; those of a
native process are text, and Fastly's are too.
