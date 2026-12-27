# LunarlightLocale

Language tags (BCP 47), the ranges someone asks for in `Accept-Language`,
and the fallbacks between locales.

```swift
import LunarlightLocale

let tag = try LanguageTag("en-latn-us").canonical()
let asked = try AcceptLanguage("nl-BE, nl;q=0.9, en;q=0.5")
let best = try asked.lookup([try LanguageTag("nl"), try LanguageTag("en")])
try LanguageTag("nl").englishName()   // Dutch
```

A tag is a value: two are equal where their texts are. `Spelling` reads and
writes a tag as another system spells it. A refusal is a `TagError`, by the
kind every language shares.

Every answer is the engine's, the Rust crate `lunarlight-locale`, and `swift
test` holds the module to the vectors of `vectors/locale/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
