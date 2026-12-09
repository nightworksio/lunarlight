# nightworksio/lunarlight-messageformat

Reads, checks and writes translated messages in ICU's MessageFormat 1 and
Unicode's MessageFormat 2, with CLDR's plural rules, and reads gettext's
`Plural-Forms`. It answers as the Rust crate `lunarlight-messageformat` does,
and the shared vectors in `vectors/messageformat` hold both to that.
PHP 8.4 on 64 bits, `nightworksio/lunarlight-bytes` and
`nightworksio/lunarlight-locale`.

```php
use Lunarlight\MessageFormat\Formatter;
use Lunarlight\MessageFormat\Message;

$message = Message::parse(<<<'MF2'
    .input {$count :number}
    .match $count
    one {{{$name} has one file}}
    *   {{{$name} has {$count} files}}
    MF2);

echo new Formatter('en')->format($message, ['name' => 'Ana', 'count' => 3]);
```

- `Message::parse` reads `mf2` or `mf1` and throws an `Unreadable` with every
  error, each its kind and its place in bytes. A message has its
  `arguments`, what to `check` for a locale (a plural category without a
  variant, one the language has not, markup that is not paired) and what to
  `compare` with the source it translates (an argument or markup one has and
  the other has not).
- A `Formatter` always answers: what could not be written is its source in
  braces, and the `Formatted` has its text, its parts and its errors. An
  `int`, a `float` or a `Number` is a number, a string is text, and a list of
  strings is a list. A `Number` keeps `1.0` as it was written, which a float
  would not.
- The application's own functions are one callable, which is given the name
  of the function and what it is called with. Whatever it throws is thrown
  once the message is written. A message calls them `Formatter::MOST_CALLS`
  (64) times at most, as the crate does: a call past that is not made, and is
  a `too_many_calls` error.
- `PluralRules` gives the cardinal or ordinal category of a number in a
  locale, the first number of each category, and CLDR's samples of the
  numbers each is for.
- `PluralForms` reads the `Plural-Forms` of a PO header within bounds,
  evaluates it as gettext does, and holds it against CLDR's categories for a
  locale. Its counts and values are 64-bit unsigned numbers, which a PHP
  integer does not hold, so they are decimal text.

A message, a locale and the values a message is written with may be what a
user wrote: every parameter that carries one is a `SensitiveParameter`.

## With `ext-lunarlight`

The extension is the Rust engine compiled. Where it is loaded and says it is
of this package's version, every class hands its work to it, and answers as it
does without it: nothing in the code that uses them changes, and the vectors
are run both ways. Text that is not UTF-8 is refused by the code here first.

The extension also writes a number, a list and a date as the locale does,
which needs the data of ICU; `Formatter::localizes()` says whether it does.
Without it a number has plain digits, a list has commas between its items,
and a date cannot be written (`unsupported_operation`).

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
