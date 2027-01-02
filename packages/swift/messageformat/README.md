# LunarlightMessageFormat

Messages in ICU MessageFormat 1 and MessageFormat 2, read, checked, compared
and written, and the plural rules of CLDR and of gettext.

```swift
import LunarlightMessageFormat

let message = try Message("{count, plural, one {# file} other {# files}}", .mf1)
let formatter = MessageFormatter(locale: "en")
try formatter.format(message, ["count": 3]).text   // 3 files
try message.check(for: "pl")                       // the categories it leaves out
try PluralRules.cardinal("pl").category(of: MessageNumber(5))   // many
```

An application's own functions are `MessageFunction`s, handed to the
formatter by name. What one throws gives the writing up, unless it is a
`FunctionError`, which the message is written with.

A message that cannot be read is an `UnreadableMessage`, with every problem,
the line it starts on and its place in bytes of UTF-8.

Every answer is the engine's, the Rust crate `lunarlight-messageformat`, and `swift
test` holds the module to the vectors of `vectors/messageformat/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
