# @nightworksio/lunarlight-messageformat

Reads, checks and writes translated messages in ICU's MessageFormat 1 and
Unicode's MessageFormat 2, with CLDR's plural rules, and reads gettext's
`Plural-Forms`. It answers as the Rust crate `lunarlight-messageformat` does,
and the shared vectors in `vectors/messageformat` hold both to that. It runs in
Node, in a browser and in a Cloudflare Worker, and is TypeScript alone: no
wasm module carries the engine.

```ts
import { Formatter, Message } from '@nightworksio/lunarlight-messageformat';

const message = Message.parse(`.input {$count :number}
.match $count
one {{{$name} has one file}}
*   {{{$name} has {$count} files}}`);

new Formatter('en').format(message, { name: 'Ana', count: 3 }).toString();
// '⁨Ana⁩ has 3 files'
```

- `Message.parse` reads `mf2` or `mf1` and throws an `Unreadable` with every
  error, each its kind, its `Place` of `@nightworksio/lunarlight-lines` (its
  first byte of UTF-8 and the line that byte is on) and the byte after its
  last, as the Rust crate counts them. A message has its `arguments`, by name
  in the order of their bytes, what to `check` for a locale (a plural category
  without a variant, one the language has not, markup that is not paired) and
  what to `compare` with the source it translates (an argument or markup one
  has and the other has not).
- A `Formatter` always answers: what could not be written is its source in
  braces, and the `Formatted` has its text, its parts and its errors. A
  `number`, a `bigint` or a `MessageNumber` is a number, a string is text, and
  a list of strings is a list. A `MessageNumber` keeps `1.0` as it was
  written, which a `number` would not. A `number` is written with the fewest
  digits that read back as it, as Rust writes a float.
- The application's own functions are given in the options with
  `functions`, by their names: each a `MessageFunction`, whose `format`
  resolves a value and whose `select` is asked of a value it said `selects`,
  with the keys of the variants and the locale, or a function that only
  formats. A function answers what it resolved to: the value, its options,
  its text or `{ error }`, its direction, whether it selects and the errors
  it recovers from; or text alone, a value that selects nothing. `select`
  answers the keys it `matches`, best first, and those it finds `bad`. An
  operand and an option are each an `Input`, a value and its options. A
  function fails by throwing a `FunctionError`, whose message is its kind,
  one of MF2's five: `bad_operand`, `bad_option`, `bad_selector`,
  `bad_variant_key` and `unsupported_operation`; whatever else it throws is
  thrown once the message is written. A message calls them, to format and
  to select, `Formatter.MOST_CALLS` (64) times at most, as the crate does: a
  call past that is not made, and is a `too_many_calls` error, and a name
  with no function is an `unknown_function` and no call.
- `PluralRules` gives the cardinal or ordinal category of a number in a
  locale, the first number of each category, and CLDR's samples of the
  numbers each is for.
- `PluralForms` reads the `Plural-Forms` of a PO header within bounds,
  evaluates it as gettext does, and holds it against CLDR's categories for a
  locale. Its counts and values are 64-bit unsigned numbers, so they are a
  `bigint`, or decimal text.
- A `Pseudo` writes a message as a pseudo-localised one of the same syntax:
  `Pseudo.preset('expanded').write('Hello {name}!', 'mf1')` is
  `[Ĥéļļö~~ {name}!~]`. Its letters are accented, each text is lengthened by
  a share in 100 and all it says is in brackets, with every argument, key
  and markup as the source writes it. Options past their bounds, and a
  message that would be written longer than one that is read, are a
  `PseudoRefused` of its kind.
- Its `laravel` writes a plain message of Laravel segment by segment:
  `Pseudo.preset('expanded').laravel('{0} None|[1,*] Some :n')` is
  `{0} [Ñöñé~~]|[1,*] [Šöɱé~~ :n]`, with each condition, `|` and `:name` as
  the source writes it.
- Its `keeping` writes a text in any other syntax around the ranges to keep,
  each by its bytes in UTF-8:
  `Pseudo.preset('expanded').keeping('Hello {{name}}!', [[6, 14]])` is
  `[Ĥéļļö {{name}}!~~~]`.
- Its `writeKeeping` and `laravelKeeping` write a message around the
  ranges its caller found in its texts, as an entity of HTML:
  `Pseudo.preset('expanded').writeKeeping('Hi &amp; {name}', [[3, 8]], 'mf1')`
  is `[Ĥí~ &amp; {name}]`.

A number and a list are written as the locale writes them, from the
data of ICU4X that the Rust crate writes them with: `1,234.5` in
`en`, `1.234,5` in `nl`, `a, b en c`. `Formatter.localizes()` is
`true`.

A date is written by the runtime's `Intl.DateTimeFormat`. Its release
of CLDR is its own, so a date can be written otherwise than the crate
writes it. V8 writes a space where CLDR has a narrow one, as before
`PM`. A locale the runtime has no dates for is written in English,
where the crate writes CLDR's root.


What is wrong with a message is a `MessageError`, and a message or a header
that cannot be read is an `Unreadable`, whose `kind` is its first error's; an
expression of `Plural-Forms` with no value for a count is an `Unevaluable`.

Each kind is the same word in every language, and each explains itself as a
problem of `@nightworksio/lunarlight-problem`. A value no message takes, an
answer of a function that is not one and a syntax there is not are a
`TypeError` or a `RangeError`.

The data is `crates/lunarlight-messageformat/data/locales.txt`, built into the
package, and a test holds the copy to it. It is CLDR's, which Unicode releases
under the Unicode License v3: plural rules, percentages, and how each locale
writes a number and a list.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.

## The runtime's Unicode

Text is put in NFC by the runtime's own `String.prototype.normalize`, by the
Unicode the engine was built with, where the Rust crate normalises by the
data of `icu_normalizer`. The letters and digits of a Laravel name are
`@nightworksio/lunarlight-unicode`'s, the crate's tables; normalisation
is left to the runtime, which a table of its own would make large.

A runtime whose Unicode is older than the unicode crate's, 17.0.0, can
answer otherwise of a character a later version added.
`tools/runtime.test.ts` fails on such a runtime.
