# The `messageformat` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the plural rules from `locales.txt` in
`crates/lunarlight-messageformat/data/`, whose README says what it holds.

`input` has one key that says what is asked. `syntax` stands beside it when that
is about messages: `mf1` or `mf2`.

| Key | What it has | The answer |
|-----|-------------|------------|
| `parse` | Messages. | `true`, or the errors of each message, under it. An error is its kind and its place. |
| `arguments` | Messages. | The arguments of each message, under it: by name, the kinds it is taken for and its place. |
| `check` | Messages, under each locale. | The findings of each message, under it. A finding is its kind, the name it is about, and its place. |
| `compare` | Translations, under each source. | The findings of each translation, under it. |
| `format` | Messages, with what they are written with. | What was written, in the same order. |
| `cardinal`, `ordinal` | Numbers, under each locale. | The plural category of each number, under it. |

A place is the first byte of the message in UTF-8, and the one after the last.

The files in `plural/` are the samples CLDR gives of its own rules, under the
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

Its answer has one or more of these, and an implementation is asked no other:

| Key | What it is |
|-----|------------|
| `text` | The message as text. |
| `parts` | The message in parts. Text is itself. |
| `errors` | The errors, each its kind and its place. |
| `an_error` | Kinds, of which at least one is among the errors. |

A part that is not text is an object with one of `value`, `isolate`, `fallback`,
and for markup `open`, `close` and `standalone`. It can have an `id`, a
`direction` (`ltr` or `rtl`) and `options`.

## The conformance suite

The files in `conformance/` are Unicode's own tests of MessageFormat 2, under
the [Unicode License V3](conformance/LICENSE.txt). `convert.py` there makes them,
and says which tests are left out. They use three functions an application would
add, so a runner has to have them:

- `:test:function` takes a number, or text that is one, and else gives
  `bad_operand`. It writes the whole part of it, and with `decimalPlaces=1` also
  the first digit after the point. It chooses the key `1` when the number is 1,
  and with `decimalPlaces=1` the keys `1.0` and then `1`. Another value of
  `decimalPlaces` than `0` and `1` gives `bad_option` and no answer. With `fails`
  it cannot `select`, cannot `format`, or neither (`always`). Another value of
  `fails` than these and `never` gives `bad_option`. A function after it has its
  options too.
- `:test:format` is the same, but nothing is chosen by it.
- `:test:select` is the same, but it cannot be written.

A value that cannot be written gives `bad_option`.
