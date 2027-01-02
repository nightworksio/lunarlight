# redact

Removing credentials from text, JSON and streams in Go, with the engine of
the Rust crate `lunarlight-redact`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/redact"
	"github.com/nightworksio/lunarlight-go/secret"
)

redactor, err := redact.New(ctx, redact.WithKnown(secret.NewNamed("DATABASE", "hunter2")))
report := redact.Report{}
text, err := redactor.Text(ctx, "password=hunter2 sent", report) // "password=[REDACTED] sent"
value, err := redactor.Value(ctx, map[string]any{"token": "abc"}, nil)
// value is map[token:[REDACTED]]; report counts what each rule took out
```

Three kinds of rule work together in a `Redactor`: by key (`Keys`), by
shape (`Shape`, with the shapes that ship in `Standard(ctx)`) and by known
value (`WithKnown`, of `secret.Secret`s, each written as `[REDACTED:NAME]`
by its name with `WithNamedKnown(true)`). Whatever is left out is what
ships: the marker `[REDACTED]`, the keys of the credential and
private-content sets, and every standard shape.

Four promises hold for every rule: the rules read the text as it arrived;
redacting twice is redacting once; a `Stream`, from `redactor.Stream(ctx)`,
answers as `Text` does wherever its bytes were cut; and twice the text is
twice the work, whatever is in it.

The engine is built with `fast-patterns`: the patterns are searched by a
machine drawn up as a text is read. On Linux, on x86-64, 1 MB of a log takes
474 ms with it and 1,671 without, and a line of 188 bytes 59 us and 172. It
costs 106 KB of the module and about 0.3 MB of memory.

`WithKnownAs("<user>", name)` writes a text of its own in place of a known
value. With `WithShortestKnown(4)`, no known value of fewer characters is looked
for, as a short one stands in every text: it is shown, and
`redactor.LeftOut(ctx)` names each.

With `WithReferences(keys)`, a secret's name under one of those keys
(`secret = "API_TOKEN"`) is left, and so is a marker
`[REDACTED:API_TOKEN]` standing alone, a name being words of capitals and
digits joined by `_`.

`WithHanded` takes the `secret.Secret`s you show a person on purpose, a
token or a signed link, each left, matched exactly, where it stands alone.
A known value is never left by a name, and what reaches past a value
handed goes.

With `WithMarkerKey`, a `secret.Secret` of 32 random bytes or more, each
marker is drawn from its value, `[REDACTED:~1f0c9ae2]`, so two places that
held one secret can be told to be the same. No guess can be tried without
the key, or without having a text of one's own redacted with it.

`redactor.Scan(text)` says what leaked: a `Sighting` for each secret, with
the `Rule` that found it and the `Offset` and `Line` it starts at, and
nothing of the secret.

Beside the redactor:

- `NewGate(ctx, secrets)` checks a text once more, for the secrets you hold,
  before it is written, and hands back a `Checked` text or `ErrLeak`. It
  shares no code with the redactor.
- `Spellings(ctx, secret)` is a known value as written and as Base64 writes it,
  each a secret to hand a redactor. A redactor finds a value a URL, a form
  or JSON escaped by itself.
- `Keys.Holds(ctx, name)` answers whether a name alone says that what is
  under it is to be removed, before there is a value:
  `Credentials().Holds(ctx, "DB_PASSWORD")`.
- `IsReference(ctx, name)` answers whether a name is one a redactor leaves as a
  reference, such as `SERVER_TOKEN`, so a program can hold its names to it.
- `NewLearned(ctx, shortest)` holds the values learned while the process runs,
  each until it can no longer be valid by the system's clock, or the one
  `Timed` gives it: a value whose expiry is known, however often it is
  sent, the margin past it. `ForGood(ctx)` turns the clock off. The clock is
  read to the millisecond, cut down, and an expiry to the millisecond, cut up.
- `NewAlike(ctx, StandardFresh())` tells whether a recorded value holds
  what is taken again, where a service makes UUIDs, hexadecimal and moments afresh
  on every run.

Rules that cannot be made are a `*RuleError`, with its `Kind`; a value with
more than `MostValues` values is `ErrTooMany`, to `errors.Is`. A redactor,
a stream, a gate and the values learned are freed when they are no longer
reached, or at once by `Close`. Every answer is the engine's, so it is the
answer of the Rust crate and every other language's package to the cases of
`vectors/redact/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
