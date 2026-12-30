# The `messageformat` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the plural rules from `locales.txt` in
`crates/lunarlight-messageformat/data/`, whose README says what it holds.

`input` has one key that says what is asked. `syntax` stands beside it when that
is about messages: `mf1` or `mf2`; `style` stands beside `placeholders` and
`placeholder_compare`, and `keys` may.

| Key | What it has | The answer |
|-----|-------------|------------|
| `parse` | Messages. | `true`, or the errors of each message, under it. An error is `[kind, line, start, end]`: its kind, its line and its place. |
| `arguments` | Messages. | The arguments of each message, under it: by name, the kinds it is taken for and its place. |
| `check` | Messages, under each locale. | The findings of each message, under it. A finding is its kind, the name it is about, and its place, and, for a key of a number that is a slip of a plural category, the category it most likely meant: the nearest within `named`'s standard budget, compared without ASCII's case. |
| `compare` | Translations, under each source. | The findings of each translation, under it. |
| `format` | Messages, with what they are written with. | What was written, in the same order. |
| `cardinal`, `ordinal` | Numbers, under each locale. | The plural category of each number, under it. |
| `plural_samples` | Locales, under `cardinal` or `ordinal`. | Under each kind and locale, by category: `integers` and `decimals`, the samples as CLDR writes them (a number, or a range `first~last`), and `more_integers` and `more_decimals`, whether CLDR's list goes on past them. |
| `plural_forms` | Values of gettext's `Plural-Forms` field. | What each is written back as, or its error, under it. |
| `plural_header` | PO headers: the `msgstr` of the entry with an empty `msgid`. | The same as for `plural_forms`, or `null` when the header has no `Plural-Forms`. |
| `plural_evaluate` | Counts, under each value of `Plural-Forms`. | The value of the expression for each count, or why it has none, and the form gettext takes, under the count. A text that is no count is answered by the message that refuses it. |
| `plural_categories` | Values of `Plural-Forms`, under each locale. | Under each value: `forms`, `names` and `findings`. |
| `placeholders` | Messages, in the syntax `style` names. | The placeholders of each message, or why it is refused, under it. |
| `placeholder_compare` | Translations, under each source, in the syntax `style` names. | What is wrong with the placeholders of each translation, under it. |
| `placeholder_lenient` | Texts, of no syntax that is said. | The marks of each text, read leniently, under it. |
| `laravel_forms` | Locales, as Laravel writes them. | The forms Laravel chooses between in each, as a `Plural-Forms` value, under it. |
| `laravel_index` | Counts, under each locale. | The index of the form Laravel takes for each count, under it. |
| `laravel_read` | Plain messages of Laravel. | The segments of each, under it. |
| `laravel_segment` | Counts, under each message, under each locale. | The index of the segment Laravel takes for each count, under it. |
| `laravel_coverage` | Plain messages, under each locale. | Under each message, `categories`, what it covers of each, and `findings`. |
| `pseudo` | Groups, each `options` and the `messages` they are for. | Under each group, in the same order: each message as it is written, or why it is not, under it. |
| `pseudo_laravel` | The same groups, of plain messages of Laravel. | The same. |
| `pseudo_keeping` | Groups, each `options` and the `messages` they are for: each text, and the ranges of its bytes to keep, `[start, end]`. | Under each group, in the same order: each text as it is written, or why it is not, under it. |
| `pseudo_write_keeping` | The same groups, of messages in `syntax`. | The same. |
| `pseudo_laravel_keeping` | The same groups, of plain messages of Laravel. | The same. |

A place is the first byte of the message in UTF-8, and the one after the last.
The line of an error is that of its first byte, counted from 1. A message's
line ends at `\n`, `\r\n` or a lone `\r`, as `lunarlight-lines` counts
them with `Ends::All`.

The files in `plural/` are the samples CLDR gives of its own rules, under
the [Unicode License
V3](../../crates/lunarlight-messageformat/data/LICENSE.txt). A category
keeps at most 8 samples of each kind, in CLDR's order; one CLDR writes with
an exponent, as `1c6`, is left out; and either makes the list go on.

`plural/samples-locales.json` holds the locales CLDR has no rules of their
own for: a region has its language's, and a language CLDR does not know has
`und`'s, `other` alone.

`format/direction.json` holds which way a locale is written where its tag
names no script: as the script its likely subtags give, so `und-IL` and
`pa-PK` are written from right to left, and `qaa` from left to right.

## gettext's `Plural-Forms`

The files in `gettext/` hold the C expression of a PO file's `Plural-Forms`
header, as GNU gettext reads and evaluates it.

- A header is written back as `nplurals=N; plural=EXPR;`, with a space on
  each side of an operator, and only the parentheses C needs. That shows how
  the expression was grouped.
- What is written is read back as the same, however few spaces the text had
  that it was read from: the longest value that is read is what the largest
  expression is written as. A node is written in 20 bytes at most, the
  digits of the largest number, and there are 256 at most, with 20 bytes
  around them.
- An error is `[kind, line, start, end]`, as for a message, but its line
  ends at `\n` and `\r\n` alone, as gettext splits a header into its
  fields: `too_long` (over
  5140 bytes), `too_many` (over 256 nodes: each `n`, number and operator),
  `too_deep` (over 32 parentheses, `!` and `?` open at once), `too_large`
  (a number past 64 bits), `syntax_error`, `forms_out_of_range` (`nplurals`
  not from 1 to 6), `unknown_field`, `duplicate_field`, `missing_nplurals`
  and `missing_plural`. The place of `too_many` is the first node past the
  bound, and that of `too_deep` the `(`, `!` or `?` that opens one too many.
  A `(` is open until its `)`, a `!` until its operand is read, and a `?`
  until its last branch is. Reading stops at the first error.
- A count and the value of an expression are decimal text, because they are
  64-bit unsigned numbers, which a JSON number does not hold. `+`, `-` and
  `*` wrap around, as C's `unsigned long` does where it has 64 bits. A value
  is the value, or `division_by_zero`, or `too_deep` where a node more than
  100 deep is reached (the root is 1 deep, a parenthesis is no node). The
  form gettext takes is the value, or 0 where there is none or it is not
  below `nplurals`.
- A text that is not decimal digits alone, or is past 64 bits, is no count,
  and is refused as `"<text>" is no count: a count is a whole number from 0
  to 18446744073709551615, in decimal`, the text quoted as Rust's `{:?}`
  writes a string. `"`, `\`, a tab, a line feed, a carriage return and U+0000 are
  `\"`, `\\`, `\t`, `\n`, `\r` and `\0`; a control, format, private-use or
  unassigned character, a space other than U+0020, a separator of lines or
  paragraphs, and a character that extends a grapheme are `\u{…}` in small
  hexadecimal digits, such as `"1\u{1}"` for a 1 and U+0001; every other
  character is itself.
- `forms` has the CLDR cardinal categories of each form, in the order zero,
  one, two, few, many, other, found by counting from 0 to 1000 and the first
  whole number CLDR gives for each category of the locale. `names` has the
  category that names each form, or `null`: its only one, or `other` when
  `other` is among several, unless another form has that name too.
- A finding is its kind and what it is about: `unevaluable` with the first
  count and why, `out_of_range` with the first count and its value,
  `unused_form` with the form, `shared_form` with the form and its
  categories, and `split_category` with the category and its forms. They
  are in that order, forms and categories in theirs.

The headers of real languages, in `gettext/cldr.json`, are written from
CLDR's rules for whole numbers, one form for each category, under the
[Unicode License V3](../../crates/lunarlight-messageformat/data/LICENSE.txt).

## Writing a message

A message of `format` has:

| Key | What it is |
|-----|------------|
| `message` | The message. |
| `locale` | The locale it is written for. |
| `arguments` | Its values: text, numbers, and lists of text. |
| `isolate` | `false` when no characters are written that keep the direction of a value from moving the text around it. They are written in MF2, and not in MF1. |
| `needs` | What the answer needs beside the engine: the data locales write `numbers`, `lists` or `dates` with. An implementation that can be built without it passes over these then. |
| `answer` | What `:test:answer` answers when it is asked to format: see below. |
| `selection` | What `:test:answer` answers when it is asked to select. |

The TypeScript package writes a date with the runtime's `Intl`, whose
release of CLDR is its own. Its runner takes a space for the narrow
no-break space that V8 writes as one, as before `PM`, and names each other
case a release of CLDR writes otherwise.

Its answer has one or more of these, and an implementation is asked no other:

| Key | What it is |
|-----|------------|
| `text` | The message as text. |
| `parts` | The message in parts. Text is itself. |
| `errors` | The errors, each `[kind, line, start, end]`, as `parse` writes one. |
| `an_error` | Kinds, of which at least one is among the errors. |
| `refused` | The kind of the error for which the message is not written at all: `request`, where an application's function answers in no shape a function's answer has. It stands alone. |

A part that is not text is an object with one of `value`, `isolate`, `fallback`,
and for markup `open`, `close` and `standalone`. It can have an `id`, a
`direction` (`ltr` or `rtl`) and `options`.

A message calls the application's functions, those that are not MF2's own,
at most 64 times when it is written, to format a value and to select by one:
a call past that is not made, and is a `too_many_calls` error at its place.
A value it was to format is written as its fallback, and a selector it was
to select by matches no key. A name the application has no function of is an
`unknown_function`, and no call.

`format/calls.json` holds the bound and one past it, of each kind of call.

## The conformance suite

The files in `conformance/` are Unicode's own tests of MessageFormat 2, under
the [Unicode License V3](conformance/LICENSE.txt). `convert.py` there makes them,
and says which tests are left out. They use three functions an application would
add, so a runner has to have them, by their names, as an application has its
functions:

- `:test:function` takes a number, or text that is one, and else fails with
  `bad_operand`. It writes the whole part of it, and with `decimalPlaces=1` also
  the first digit after the point. Another value of `decimalPlaces` than `0` and
  `1`, a list among them, fails with `bad_option`. It resolves to the number,
  with its own options and those of the value it was given, its own first, and
  it selects. With `fails=format` or `fails=always` it cannot be written. Another
  value of `fails` than these, `select` and `never` is a `bad_option` it
  recovers from.
- Asked to select by a value it resolved, with keys, it matches `1` when the
  number is 1, and with `decimalPlaces=1` `1.0` and then `1`, of those that are
  among the keys, and finds each key bad that is no number as MF2 writes one.
  With `fails=select` or `fails=always` it fails with `bad_selector`.
- `:test:format` is the same, but it does not select.
- `:test:select` is the same, but it cannot be written.

A value that cannot be written has `bad_option` as the error that stops it.

`format/functions.json` uses a fourth, of its own: `:test:locale` writes the
text or number it is given as it is, resolves to it, and selects; without one
it fails with `bad_operand`. Asked to select, it matches the key that is the
locale it is given, as its tag is written, and finds no key bad.

It uses a fifth, `:test:answer`, as `format/answers.json` does, which
answers what the message's `answer` and `selection` hold, as they are: an
object is the host's own map of fields, such as an object in TypeScript and
an array in PHP, and `null` is its null. What every implementation makes of
an answer is the same:

- An answer is text alone, or an object of `value`, `text`, `options`,
  `direction`, `selects` and `errors` and no other field, and `value` and
  `text` are there and not null. A selection is an object of `matches` and
  `bad` and no other field, and `matches` is there.
- `direction` that is null is not there. Every other field that is null,
  or is there with another type than its own, is refused: `options` an
  object, `direction` text, `selects` true or false, and `errors`,
  `matches` and `bad` lists of text.
- A value is read last, and in an option its own options before its
  value, so that of an answer with two faults every implementation refuses
  the same one. A value of `{"number": "x"}` is a number the bridge
  refuses as `not_a_number`, and no value at all to a host; beside a kind
  of error that is none, the kind is what is refused.

A runner whose functions answer in types of their own passes over an answer
its types cannot hold. The crate's, whose functions answer in Rust's, passes
over every message that is `refused`, and answers the rest.

Go's passes over an answer that is neither text nor an object, and an answer
or a selection with a null, with a field of another name or of another type
than its own, or without `text` or `matches`. Python's passes over a
selection with a field of another name, or without `matches`.

## A pseudo-localised message

The files in `pseudo/` hold messages written as pseudo-localised ones of
the syntax they are in, as `Pseudo::write` writes them.

- `options` is `{ "preset" }`, the name of a preset in the crate's
  `tables.json`, or all four of `accents` (true or false), `share` (a
  whole number, not below 0), `open` and `close` (text).
- A message that is written is its text. A tag in it, as `<b>`, is
  written as it is and is not lengthened. An address in brackets, as
  `<ann@example.org>`, is no tag.
- One that is not is `[kind]`: `share_out_of_bounds` (over 200),
  `bracket_too_long` (over 16 bytes of UTF-8), `bracket_character` (one of
  ``{}#'\|.<>:``, or U+0000 to U+001F or U+007F to U+009F) or
  `pseudo_too_long` (what would be written is over 65536 bytes).
- The options are looked at first, the share before the brackets, and
  `open` whole, its length first, before `close`.
- A message that cannot be read is `[kind, line, start, end]`, the first
  error `parse` gives.

`pseudo/laravel.json` holds plain messages of Laravel, as `Pseudo::laravel`
writes them, and has no `syntax`. Every text is one, so none is refused
but for its options or its length.

- Each segment between two `|` is written by itself, and the condition it
  begins with, as `{0}` or `[2,*]`, as it is.
- A placeholder, as `placeholders` reads one of the style `laravel`, is
  written as it is, and is not lengthened for. Every other colon is text.
- The brackets are within the space a segment begins and ends with: a
  space, and U+0009 to U+000D. A segment without a condition that would
  begin with one in its brackets has none.
- `open` that ends with a letter, a digit or `_` is left out of a segment
  that begins with a placeholder. `close` that begins with one is left out
  of a segment that ends with a placeholder or a colon.

`pseudo/keeping.json` holds texts in a syntax neither of the two reads, as
`Pseudo::keeping` writes them, and has no `syntax`.

- What is in a range is written as it is, is not lengthened for and is
  read for nothing. Every other character is text, or of a tag.
- The text is lengthened once, however many ranges are in it, and the
  brackets are around the whole of it, with the space it begins and ends
  with.
- Two ranges may touch, and one may be empty.
- `keep_out_of_place` is a range that starts before the one before it
  ends, ends before it starts or past the text, or starts or ends within a
  character, and one with a place below 0. The length of the text is looked
  at first, then the ranges, then the length of what would be written.

`pseudo/write-keeping-mf1.json` and `pseudo/write-keeping-mf2.json` hold
messages written as `Pseudo::write_keeping` writes them, and
`pseudo/laravel-keeping.json` plain messages of Laravel as
`Pseudo::laravel_keeping` does.

- A message is written as `pseudo` and `pseudo_laravel` write it, but for
  the characters of its texts that the ranges hold: those are written as
  they are, with the escapes of the syntax, and are not lengthened for.
- A character is in a range by the byte the source writes it at: after
  the `\` that escapes it in MF2, and the first of two apostrophes in MF1.
  A range may reach over an argument, a condition or a `|`, which are
  written as they are in any case.
- A message that cannot be read is refused before its ranges are looked
  at, and a plain message of Laravel by its length first, as above.

## Placeholders

The files in `placeholder/` hold the placeholders of the syntaxes catalogs
write messages in, as `lunarlight_messageformat::placeholder` reads them.
They are the crate's alone: the PHP extension, the TypeScript package and
the bridge do not carry it, and their runners pass over this directory.

- `style` is one of `icu`, `mf2`, `laravel`, `mustache`, `i18next`,
  `vue_i18n`, `printf`, `android`, `apple`, `python_percent` and
  `python_brace`. What each reads is written on the function of its name.
- `delimiters`, beside an `i18next` style, is the prefix and the suffix of
  its values, `["{", "}"]`, as `placeholder::i18next_with` reads them.
- `keys`, beside the `laravel` style, is what the application passes, as
  `placeholder::laravel_with` and `compare_laravel_with` take it.
- A placeholder is `[start, end, kind, refers, format, conversion]`: its
  place; `named`, `positional`, `next`, `linked` or `markup`; the name or
  key it refers to, or for `positional` and `next` the argument's place as
  a number, counted as its syntax counts (`printf`, `android` and `apple`
  from 1, the rest from 0); its format, as the message writes it, or `""`;
  and its conversion, or `null`. Placeholders are in the order of their
  first byte, the one that holds another first.
- A refused message is `{ "error": [kind, line, start, end] }`, its line
  as a message's: `too_long` (over
  65536 bytes), `too_many` (over 1024 placeholders, at the first past
  them), `too_large` (an argument past 1024), `unterminated`,
  `unknown_conversion`, `mixed_arguments`, `not_positional`, `bad_position`,
  `empty_name`, `bad_name`, `bad_escape`, `unmatched_brace`,
  `set_delimiters` or `too_deep`; or for `icu` and `mf2` the first error
  `parse` gives. Only the first is answered.
- What is wrong with a translation is `[kind, placeholder, refers, start,
  end]`: `missing`, `unknown`, `other_conversion` or `other_count`; what
  the placeholders are about, as a placeholder's `kind` and `refers` say,
  with a `next` answered as the `positional` of its place; and the place of
  the first of them, in the source for `missing` and in the translation
  otherwise. The source's `missing` come first, in its order, and then the
  rest, in the translation's.
- Laravel replaces a key and leaves the text written against it, so its
  placeholders are compared by their keys. A name that letters of another
  script follow is the key before them: `:secondsс` is `seconds`. A name
  in ASCII alone is the longest such key of either message that it begins
  with, or its own: `:nmin` is `n` beside `:nм`, and `nmin` beside `:n`.
- With `keys`, a placeholder is the longest key that stands after a colon,
  as it is, in capitals or with a capital first, and its place ends with the
  key: `:nmin` is `:n` where `n` is passed. Where none stands the message is
  read and compared as it is without `keys`.
- A mark of a text read leniently is a placeholder, `[start, end, style,
  kind, refers, format, conversion]`, with the syntax that reads it and
  the rest as a placeholder says it; or a tag, `[start, end, "tag", kind,
  name]`, whose kind is `open`, `close` or `standalone`. Marks are in the
  order of the text, and none overlaps another.

## Laravel's plain messages

The files in `laravel/` hold what Laravel's translator does with a plain
message, as `lunarlight_messageformat::laravel` has it. They are the
crate's alone, as `placeholder/` is.

- A locale is the text Laravel is given, matched whole and with its case
  against the locales its `MessageSelector::getPluralIndex` names: `pt_BR`
  has the rule of Portuguese, and `pt-BR`, like every locale Laravel does
  not name, has one form.
- The forms are written as the `Plural-Forms` value of the same rule for a
  whole count that is not below 0, and a count is decimal text, as for
  `plural_evaluate`.
- A segment is where it begins and ends in the message, where its text
  begins, and the name of its condition: `bare`, `counts`, `no_count` or
  `unread`. One of `counts` has its first and its last count after that,
  as decimal text, and `*` is the largest count there is.
- A category is its name and how far the message covers it: `fully`,
  `partly` or `not_at_all`. Only the categories a whole count has are
  there, in CLDR's order.
- A finding is its name and what it is about. `too_many_segments` has how
  many there are, `too_many_counts` how many would be tried, as decimal
  text, and `empty_condition` and `unused_segment` the segment.
  `partly_covered` and `not_covered` have the category, the first count
  that strays, and the segment it takes. `missing_form` has the form and
  the first count of it that no condition holds.

The answers of `laravel/coverage/walked.json` and
`laravel/coverage/categories.json` were found by trying every count up to
a few thousand, one by one. Those of `laravel/coverage/wide.json` have
ranges and rules too long for that.
