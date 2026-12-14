# messageformat

Reading, checking and writing translated messages in Go, in ICU
MessageFormat (`mf1`) and MessageFormat 2 (`mf2`), with CLDR's plural rules
and gettext's `Plural-Forms`, with the engine of the Rust crate
`lunarlight-messageformat`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/messageformat"

message, err := messageformat.Parse("{You have {$count} files}", messageformat.MF2)
written, err := messageformat.NewFormatter("en").Format(message, map[string]any{"count": 3})
// written.Text is "You have 3 files"
findings, err := message.Check("nl")
rules, err := messageformat.Cardinal("nl")
category, err := rules.Category("1") // "one"
```

A `Message` is read once and then asked about: its `Arguments`, what a
translator should look at in it (`Check`), and how it differs from its
source (`Compare`). A message that cannot be read is an
`*UnreadableError` listing every `Problem`. A `Formatter` writes a message
for a locale with arguments, each a text, a list of texts, a `Number` (which
keeps its spelling, so `1.0` stays `1.0`) or a number of Go's, and asks the
application's own functions through a `Function`, which answers a `Call`
with what it `Resolved` it to or refuses it with a `*FunctionError`. A
function may call this package itself. `Cardinal` and `Ordinal` are CLDR's
plural rules of a locale, and `ParsePluralForms` and `PluralFormsFromHeader`
read gettext's field, whose expression may be an `*UnevaluableError` for a
count.

A message, plural rules and a field read are freed when they are no longer
reached, or at once by `Close`. Every answer is the engine's, the answer of
the Rust crate and every other language's package to the cases of
`vectors/messageformat/` a binding answers, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
