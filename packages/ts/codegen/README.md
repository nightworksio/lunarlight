# @nightworksio/lunarlight-codegen

What a code generator writes for each language, as the Rust crate
`lunarlight-codegen` writes it: names cased and kept clear of reserved words,
string literals that say exactly their text, and indented lines with doc
comments, for Rust, TypeScript, PHP and Python. It needs
`@nightworksio/lunarlight-bytes` and `-shown`, and nothing of Node's: it runs
in a Worker as it does in Node.

```ts
import { identifier, literal, Writer } from '@nightworksio/lunarlight-codegen';

identifier('rust', 'Type', 'snake', 'member'); // 'r#type'
identifier('php', 'list', 'pascal', 'type'); // 'List_'

new Writer('php').doc('What it says.').line(`const NOTE = ${literal('php', 'Say "$name"')};`).text;
// /** What it says. */
// const NOTE = 'Say "$name"';
```

- `words` splits a name into words: a run of ASCII letters and digits, split
  again where an upper-case letter follows a lower-case one (`userId`) or
  starts a word after an acronym (`HTTPServer`), a digit carrying on its word
  (`HTTP2`, `2fa`). Every other character parts words, beyond ASCII among
  them. `cased` joins them as `snake`, `screaming_snake`, `kebab`, `camel` or
  `pascal` case, with `_` between two runs of digits.
- `reserved` lists the words a name cannot be in each place (`type`,
  `function`, `variable`, `member`), each list written out from the source it
  cites; PHP's are read in any case. `unreserved` writes a raw identifier in
  Rust where one can be and adds `_` elsewhere, and `identifier` cases a text,
  puts `_` before a leading digit and keeps the name clear of them, or answers
  `undefined` where the text has no word.
- `literal` writes a string literal the language reads back as exactly its
  text: the quote and the backslash escaped, `$` in PHP's double quotes, and
  every control character, every character that shows as nothing and every
  space that is not U+0020 as the language's escape, every character beyond
  ASCII too with `{ ascii: true }`. The quote is the preferred one unless the
  other needs fewer escapes; PHP's single quotes give way where a character
  needs an escape.
- `Writer` indents lines by the language's own indent or the one given, and
  writes doc comments and comments in each language's form, which nothing in
  their text can end early: `*/` in a block, `?>` in a PHP comment, a line
  separator, or a coding declaration in Python's first two lines.

A text that holds half of a character, a surrogate without its pair, is
refused with a `HalfCharacter`, a `TypeError`, since the Rust crate takes text
and nothing else; a name reads code units, and one beyond ASCII parts two
words. The answers are those of `vectors/codegen/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
