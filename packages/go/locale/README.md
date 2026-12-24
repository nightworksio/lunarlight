# locale

Language tags (RFC 5646), the ranges someone asks for (RFC 4647),
`Accept-Language` (RFC 9110), and how systems spell a language their own
way, in Go, with the engine of the Rust crate `lunarlight-locale`, embedded
in the module `github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/locale"

tag, err := locale.ParseTag("nl-be")    // nl-BE
most, err := tag.Maximize()             // nl-Latn-BE
posix, err := tag.Spelled(locale.POSIX) // nl_BE.UTF-8
accept, err := locale.ReadAcceptLanguage("fr;q=0.5, nl-BE")
best, err := accept.Lookup(available)   // one of available, or nil
```

A `Tag` and a `Range` are read from their text, which may be any bytes, as
a header or a file hands them over: their length first, and then that they
are UTF-8. A refusal is a `*TagError` of the engine's `Kind`, with the
`Subtag` it is refused for where it names one.

A tag knows its parts, its canonical form, whether each subtag is
registered, its likely script and region, its names in English and in its
own language, and the way it is written.

`Tag.Addressing` is the words its language addresses a reader with,
formally and informally, as German `Sie` and `du`: or that it has one way
only, or that nothing is known of it. `Tag.AddressMarks` finds them in a
text, each with whether it is ambiguous and its `Start` and `End` in
bytes, so that the word is `text[Start:End]`.

A choice among the available tags, `Lookup`, `Filter` and
`AcceptLanguage.Lookup`, answers with the very tags it was handed; an
`Accept-Language` header is never refused. `ReadSpelled`, `ReadAnySpelled`
and `Tag.Spelled` read and write a language as POSIX, Android and others
spell it.

A tag, a range and a header read are freed when they are no longer
reached, or at once by `Close`. Every answer is the engine's, the answer of
the Rust crate and every other language's package to the cases of
`vectors/locale/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
