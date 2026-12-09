# nightworksio/lunarlight-codegen

What a code generator writes for each language, as the Rust crate
`lunarlight-codegen` writes it: names cased and kept clear of reserved words,
string literals that say exactly their text, and indented lines with doc
comments, for Rust, TypeScript, PHP and Python. PHP 8.4,
`nightworksio/lunarlight-bytes` and `nightworksio/lunarlight-shown`.

```php
use Lunarlight\Codegen\Casing;
use Lunarlight\Codegen\Language;
use Lunarlight\Codegen\Place;
use Lunarlight\Codegen\Writer;

$field = Language::Rust->identifier('Type', Casing::Snake, Place::Member); // r#type
$class = Language::Php->identifier('list', Casing::Pascal, Place::Type);   // List_

echo (new Writer(Language::TypeScript))
    ->doc('What it says. */ is text here.')
    ->line('const NOTE = ' . Language::TypeScript->literal('Say "${name}"') . ';')
    ->text();
// /** What it says. *\/ is text here. */
// const NOTE = 'Say "${name}"';
```

- `Casing::words()` splits a name into words: a run of ASCII letters and
  digits, split again where an upper-case letter follows a lower-case one
  (`userId`) or starts a word after an acronym (`HTTPServer`), a digit
  carrying on its word (`HTTP2`, `2fa`). Every other character parts words,
  beyond ASCII among them. A `Casing` joins them as snake, screaming snake,
  kebab, camel or Pascal case, with `_` between two runs of digits.
- `Language::reserved()` lists the words a name cannot be in each `Place`
  (a type, a function, a variable, a member), each list written out from the
  source it cites; PHP's are read in any case. `unreserved()` writes a raw
  identifier in Rust where one can be and adds `_` elsewhere, and
  `identifier()` cases a text, puts `_` before a leading digit and keeps the
  name clear of them, or answers null where the text has no word.
- `Language::literal()` writes a string literal the language reads back as
  exactly its text: the quote and the backslash escaped, `$` in PHP's double
  quotes, and every control character, every character that shows as nothing
  and every space that is not U+0020 as the language's escape, every
  character beyond ASCII too with `new Style(ascii: true)`. The quote is the
  preferred one unless the other needs fewer escapes; PHP's single quotes
  give way where a character needs an escape.
- `Writer` indents lines by the language's own `Indent` or the one given, and
  writes doc comments and comments in each language's form, which nothing in
  their text can end early: `*/` in a block, `?>` in a PHP comment, a line
  separator, or a coding declaration in Python's first two lines.

Text that is not UTF-8 is refused with a `ValueError`, since the Rust crate
takes text and nothing else; a name reads bytes, and a byte beyond ASCII
parts two words. The answers are those of `vectors/codegen/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
