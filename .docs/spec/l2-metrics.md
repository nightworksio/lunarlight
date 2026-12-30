# Lunarlight — specification, L2 engine of metrics

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. This is the engine that answers
questions about metrics. The formats they are served in are L1's
[`exposition`](l1-formats.md).

The others are in [L2 engines](l2.md) and the pages it names.

## L2 `lunarlight-promql` (Rust only)

- PromQL, Prometheus' query language, read and answered, and Prometheus'
  HTTP API over it. `Query::parse` reads a query and checks it whole;
  `Engine::instant` answers it about one moment and `Engine::range` over
  many; `Api::answer` takes a request's parameters and gives a status and a
  JSON body.
- **The samples are behind a port.** `Samples` has three methods: `select`,
  the series that match with their samples between two moments; `series`,
  their labels alone; and `metadata`, what is known of a metric. An engine
  asks once for each selector, for what every step needs, and says how much
  it takes at most. Then it works the answer out without waiting.
- **The language is Prometheus 3.17's, its stable part whole.** Every
  operator with `bool`, `on`, `ignoring`, `group_left` and `group_right`,
  every stable aggregation and function, `offset`, `@`, subqueries, lengths
  worked out from others, `anchored` and `smoothed`, and names in UTF-8.
- What stands behind Prometheus' flags for experiments is refused with the
  kind `experimental` and its name: `limitk`, `limit_ratio`, `fill` and
  eighteen functions. A metric's name may still be one of those words.
- **The answers are Prometheus' own.** Its test suite is in
  `vectors/promql/suite/`: `rate` is drawn to the ends of its range by the
  same rule, sums keep what they round off in the same order, a stale marker
  ends a series, and a histogram's buckets are mended and noted alike. The
  warnings and infos have Prometheus' words.
- **Native histograms are not carried.** A store hands in numbers. The
  functions that read native histograms answer nothing for them, as
  Prometheus' do, and the operators `</` and `>/` say so in an info.
- Where Prometheus leaves an order open there is one: of equal values
  `topk` keeps those first by their labels, and a vector of one moment is in
  the order of its labels until a function orders it.
- `Engine::delayed_names` keeps a metric's name until the query is
  answered, an experiment of Prometheus that its own suite runs with. It is
  off, as there.
- `Limits`, each checked before the work it bounds: 16 KiB of a query,
  128 levels, 100 regular expressions of 1 MiB each, 11 001 steps, 50 000
  series, 10 million samples read and worked out, 500 million looked at in
  windows, 50 million bytes of labels read by expressions, and 2 minutes by
  the engine's clock. The matches of one request for series share the last
  two. A query that needs more is refused by the bound it passed, and never
  answered in part.
- **What expressions read is counted by the store**, which is what asks them:
  `Selection::selects` takes each label's bytes, and one more, from what the
  whole query has left, times 1, 4, 16 or 64 by how large the expression is
  compiled, and answers `too_much_work` where there is no more.
- **The limits can be found and not only guessed.** `Answer::cost` and
  `Reply::cost` say what an answer took of `samples`, `reads` and `work`, and
  limits of exactly that answer it again. `Memory::shares` says how many
  series each target holds.
- **The API** has `query`, `query_range`, `series`, `labels`,
  `label/<name>/values` and `metadata`, each an `Endpoint` that says its
  methods. Parameters are read from the address and from a form. An answer
  is Prometheus' envelope, with its error types and their statuses; a value
  is a text, so that `NaN` and `+Inf` are written. Message texts are this
  component's.
- It opens no socket and asks nobody who they are: whoever serves it
  decides who may ask.
- `Memory` is a bounded store behind the port, for tests and small programs.
  `scrape` takes what `exposition` read of a target, with the target's
  labels, and marks as ended the series that are gone; the oldest samples of
  a series make room for the newest, and `forget` lets go of what is old,
  with the targets and the metadata nothing is left of. A sample dated more
  than ten minutes after its scrape is left out, as Prometheus leaves it.
- `Memory` asks no expression while a writer waits: a question is about the
  series as they were when it came. A target that names new series without
  end fills its own share, 2 000 of the 10 000, and `scrape` then answers
  `target_full` for it alone, until `forget` has let go of enough of them.
- `testkit`'s `FakeSamples` holds a test's series, fails, and answers late or
  never.
- `Answer`, `Reply` and `Metadata` are `#[non_exhaustive]`, open to fields
  to come; a store builds `Metadata` with `Metadata::new`, `with_help` and
  `with_unit`. `Sample` and `Series` are plain data.
- An error is a `Kind`, the byte of the query it is about with its line and
  column, `1:5`, as Prometheus' API words one (the exception ADR-0008
  names), counted through `lunarlight-lines`, and no part of it. `Debug`
  shows a label's name and never its value. Each error explains itself
  behind the `problem` feature. Vectors under `vectors/promql/`.
- Rust only (ADR-0007): who answers PromQL is a server that keeps metrics,
  and an application in another language asks one over HTTP.
- What each refusal says is a message of the crate's catalog, and `said()`
  its id with its arguments, a query's with the line and the column around
  it. The answers of the HTTP API stay in Prometheus's own words.
