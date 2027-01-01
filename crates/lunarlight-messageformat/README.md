# lunarlight-messageformat

Layer 2, engines: translated messages, in ICU's `MessageFormat` 1 (MF1) and
Unicode `MessageFormat` 2 (MF2), through one syntax tree.

- `Message::parse` reads either `Syntax`, and says of everything that
  is wrong where it is: a `Place`, the byte and its line, and the byte
  after the last it is about.
- `Message::arguments` is what a message needs, `Message::check` what is
  wrong with it in its language, and `Message::compare` what is wrong with
  it as a translation.
- `Formatter` writes a message, as text or in parts, with the
  application's own `MessageFunction`s by their names. A function resolves a
  value, says whether it selects, and is asked to select by the keys of
  the variants and the locale; it fails by one of MF2's five kinds of a function's
  error, a `FunctionErrorKind`.
- `PluralRules` are those of every language in CLDR, with CLDR's
  samples of the numbers each category is for.
- `PluralForms` is gettext's `Plural-Forms` header of a PO file: read
  within bounds, evaluated for a count as gettext does, and matched with
  CLDR's categories by `PluralForms::categories`, which says which
  category each `msgstr[n]` is for and where the header and CLDR
  disagree.
- `Pseudo` writes a message as a pseudo-localised one of the same
  syntax: its text accented, lengthened and in brackets, and every
  argument, variant and markup as it was. A plain message of Laravel it
  writes segment by segment, with its conditions and names as they were.
  A text in another syntax it writes around the ranges its caller says to
  keep, and a message of any of them around those its caller found in its
  texts.
  `Message::said_in` is where in a message what it says at once is.
- `placeholder` reads the placeholders of the other syntaxes catalogs
  write messages in (Laravel, Mustache, i18next, vue-i18n, `printf`,
  Android, Apple and Python's two), each with its bytes, and holds a
  translation's to its source's. Laravel's are compared by the keys the
  application passes, where the caller knows them. An Android string is
  read as its resource writes it, or as the text its escapes give.
  `placeholder::lenient` reads a text of no known syntax for what any
  of them reads, and its tags. It is Rust alone: the PHP extension and
  the TypeScript package do not carry it.
- `laravel` has what Laravel's translator does with a plain message.
  The forms it chooses between for a count in each locale, by Laravel's
  own table and not CLDR's, are a `PluralForms`. A message is read
  into its segments and their conditions, with the segment a count
  takes, and checked for what its conditions cover of a locale's
  categories. It is Rust alone too.

The PHP extension and the TypeScript package answer the same cases,
in `vectors/messageformat/`.

The `numbers`, `lists` and `dates` features write with ICU4X's data. The
TypeScript package writes a number and a list from `data/locales.txt`, which
holds the same data, and a date with the runtime's `Intl.DateTimeFormat`,
whose release of CLDR is the runtime's own.

## The languages of its dates

With the `dates` feature a build carries the dates of every language in
CLDR, which is more than half of a wasm module. One made for a few names
them in `LUNARLIGHT_DATE_LANGUAGES`, beside the `ICU4X_DATA_DIR` with
their data, and numbers and lists stay in every language.
`.github/scripts/date_languages.py` makes that data and prints both.

The program says which it writes, `dates_in!("en", "nl")`, and fails to
build where one of them is not carried. A language nobody asked for is
written by CLDR's root, as `2026 M01 2`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
