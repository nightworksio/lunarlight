# messageformat

Reading, checking and writing translated messages in Go, in ICU
MessageFormat (`mf1`) and MessageFormat 2 (`mf2`), with CLDR's plural rules
and gettext's `Plural-Forms`, with the engine of the Rust crate
`lunarlight-messageformat`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/messageformat"

message, err := messageformat.Parse(ctx, "{You have {$count} files}", messageformat.MF2)
written, err := messageformat.NewFormatter("en").Format(ctx, message, map[string]any{"count": 3})
// written.Text is "You have 3 files"
findings, err := message.Check(ctx, "nl")
rules, err := messageformat.Cardinal(ctx, "nl")
category, err := rules.Category(ctx, "1") // "one"
```

A `Message` is read once and then asked about: its `Arguments`, what a
translator should look at in it (`Check`), and how it differs from its
source (`Compare`). A message that cannot be read is an
`*UnreadableError` listing every `Problem`: its kind, the line its first
byte is on, and its bytes.

A `Formatter` writes a message for a locale with arguments, each a text, a
list of texts, a `Number` (which keeps its spelling, so `1.0` stays `1.0`)
or a number of Go's, and asks the application's own functions by their
names (`WithFunction`). Each is a `MessageFunction`, or a `FormatFunction`
that only formats:

- `Format` answers a `Call`, whose operand and options are each an
  `Input`, a value and its options, with what it `Resolved` it to, its text
  or the kind of the error that `Stopped` it, and whether it `Selects`;
- `Select` is asked of such a value with the keys of the variants and the
  locale, and answers a `Selection`, the keys it matches, best first, and
  those it finds bad.

A function fails with a `*FunctionError` of one of MF2's five kinds, whose
message is the kind, and may call this package itself.

`Cardinal` and `Ordinal` are CLDR's plural rules of a locale, and
`ParsePluralForms` and `PluralFormsFromHeader` read gettext's field, whose
expression may be an `*UnevaluableError` for a count.

`NewPseudo` and `PseudoPreset` make a `Pseudo`, whose `Write` answers a
message as a pseudo-localised one of the same syntax: its letters accented,
each text lengthened by a share in 100, and all it says in brackets.
Options past their bounds, and a message that would be written too long,
are a `*PseudoRefusedError` of its kind.

Its `Laravel` writes a plain message of Laravel segment by segment, with
its conditions, each `|` and every `:name` as they are. Its `Keeping`
writes a text in any other syntax around the ranges of its bytes it is
told to keep, such as the placeholders a regular expression found.
`WriteKeeping` and `LaravelKeeping` write a message around those found in
its texts.

A message, plural rules and a field read are freed when they are no longer
reached, or at once by `Close`. Every answer is the engine's, the answer of
the Rust crate and every other language's package to the cases of
`vectors/messageformat/` a binding answers, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
