# lunarlight-messageformat

Reading, checking and writing translated messages in Python, in ICU
MessageFormat (`mf1`) and MessageFormat 2 (`mf2`), CLDR's plural rules, and
gettext's `Plural-Forms`, with the engine of the Rust crate
`lunarlight-messageformat`, reached through `lunarlight-native`.

```python
from lunarlight.messageformat import Formatter, Message, PluralRules

message = Message.parse("You have {$count :number} files")
Formatter("nl").format(message, {"count": 3}).text
message.arguments()  # {'count': Argument(kinds=[...], start=..., end=...)}
PluralRules.cardinal("en").category("1.0")  # 'other': 1.0 is not 1
```

A `Message` is read once, raising `Unreadable` with every error it holds,
and then asked about: its `arguments()`, what a translator should look at
in it for a locale (`check`), and how a translation differs from its
source (`compare`), each a `Finding` with its kind, the name it is about
and its place. A place is the first byte of the message in UTF-8 and the
one after the last. An `Error` also has the line its first byte is on.

A `Formatter(locale, isolate=None, functions=None)` writes a message with
arguments: texts, lists of texts, numbers, and a `Number` or a `Decimal`
where the spelling of a number matters.

The application's own functions are a mapping of them by name, each a
`MessageFunction` or a callable that only formats:

- its `format` is handed a `Call`, whose operand and options are each an
  `Input`, a value and its options, and answers text alone or a `Resolved`
  value with its text or `{"error": kind}` and whether it `selects`;
- its `select` is handed such a value, the keys of the variants and the
  locale, and answers a `Selection`, the keys it matches, best first, and
  those it finds bad.

A function fails by raising `FunctionError` with one of
`FUNCTION_ERROR_KINDS`, MF2's five, whose message is the kind. The answer
is a `Formatted` text with its parts and the errors found while writing it.

`PluralRules.cardinal` and `PluralRules.ordinal` give a locale's category
of a number, its rules and CLDR's samples. `PluralForms` reads a
`Plural-Forms` field or a PO header, evaluates it for a count, raising
`Unevaluable` where it has no value, and says how its forms go with the
categories CLDR gives a locale.

A `Pseudo(accents, share, open, close)`, or `Pseudo.preset("expanded")`,
writes a message as a pseudo-localised one of the same syntax with
`write(text, syntax)`: its letters accented, each text lengthened by the
share in 100, and all it says in brackets. Options past their bounds, and
a message that would be written too long, raise `PseudoRefused` with its
`kind`.

`laravel(text)` writes a plain message of Laravel segment by segment, with
its conditions, each `|` and every `:name` as they are.
`keeping(text, [(6, 14)])` writes a text in any other syntax around the
ranges of its bytes to keep, such as the placeholders the caller found.
`write_keeping` and `laravel_keeping` write a message around those its
caller found in its texts.

Every answer is the engine's, the answer of the Rust crate, the PHP
extension and the TypeScript package to the cases of
`vectors/messageformat/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
