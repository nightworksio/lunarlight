# @nightworksio/lunarlight-codegen

What a code generator writes for each language, as the Rust crate
`lunarlight-codegen` writes it: names cased and kept clear of reserved words,
string literals that say exactly their text and indented lines with doc
comments, for Rust, TypeScript, PHP, Python, Go, Java and Swift, and a
client's types from a schema's model for the first four.

It needs `@nightworksio/lunarlight-shared`, `-schema` and `-shown`, and
nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { identifier, literal, Writer } from '@nightworksio/lunarlight-codegen';

identifier('rust', 'Type', 'snake', 'member'); // 'r#type'
identifier('php', 'list', 'pascal', 'type'); // 'List_'

new Writer('php').doc('What it says.').line(`const NOTE = ${literal('php', 'Say "$name"')};`).text;
// /** What it says. */
// const NOTE = 'Say "$name"';
```

- `cased` is `@nightworksio/lunarlight-named`'s, exported here too, and
  `words` is named from that package. `words` splits a name into words: a run of ASCII letters and digits, split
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
- `Scope` holds the names of one scope, of one place in one language. Its
  `numbered` writes a name as `identifier` does and gives one that is taken
  the first number from 2 that frees it (`user_id_2`, `UserId2`); its
  `reported` cases a text and takes the name as it is, so `a.b` and `a_b`
  clash in snake case. Each throws an `Unnamed` whose `refusal`
  says why by its `kind`: `empty`, `malformed`, `long`, `reserved`, `taken`
  (with the `first` source, which has the name) or `full`. A text that is
  reported and holds a letter, a number or a combining mark beyond ASCII
  is `malformed`, with the first of them as `held`; the letters, the
  numbers and the marks are the tables of the crate `lunarlight-unicode`,
  which the package reads through `@nightworksio/lunarlight-unicode`. A name is ASCII
  letters, digits and `_`; names that differ in case alone are one in PHP's
  types and functions and with `{ folded: true }`; and a scope holds 1024
  names of 255 bytes unless its `names` and `length` say otherwise.
- `literal` writes a string literal the language reads back as exactly its
  text: the quote and the backslash escaped, `$` in PHP's double quotes, and
  every control character, every character that shows as nothing and every
  space that is not U+0020 as the language's escape, every character beyond
  ASCII too with `{ ascii: true }`. The quote is the preferred one unless the
  other needs fewer escapes; PHP's single quotes give way where a character
  needs an escape.
- `property` writes a property's name as TypeScript reads one: bare where it
  is ASCII letters, digits, `_` and `$` that no digit starts, a kept word
  among them, and otherwise a string literal. A name of digits is quoted,
  since bare it is a number, and `__proto__`, `constructor` and `prototype`
  are computed, `["__proto__"]`, where each is a name and nothing else.
- `Writer` indents lines by the language's own indent or the one given, and
  writes doc comments and comments in each language's form, which nothing in
  their text can end early: `*/` in a block, `?>` in a PHP comment, a line
  separator, or a coding declaration in Python's first two lines.
- `inert` writes a text from anywhere for a writer's `doc`, so that Markdown,
  a tag or a test runner reads its characters and nothing else: a line
  loses the spaces around it, ``\ ` * _ [ ] | ~ @`` are written after a
  backslash, `&`, `<` and `>` as entities, and so is a mark that starts a
  line as a heading, a list or a directive would, or an address as a link.
- `span` writes a text as Markdown's inline code, which its own backticks
  cannot end. It escapes nothing, so it is for a reader of Markdown.
- `Generator` writes the types of a client from a schema's `Model`, a file
  for each type, in the order of their paths: serde's structs and enums in
  Rust, interfaces in TypeScript, final readonly classes with phpstan's types
  in PHP (in the namespace given, `Types` by default) and dataclasses in
  Python. A field that may be left out is told apart from one that may be
  null in each. A type written in place is named by where it is
  (`PetOwner`), the document's by the root given (`Root` by default). `kept`
  hands every file to the language's grammar and throws an `Unread` for the
  first it does not read.
- The Rust is written as rustfmt writes it and the TypeScript as Prettier
  does, each with its defaults, so `cargo fmt --check` and `prettier --check`
  pass over the files. A line a long name makes too wide is broken where the
  formatter breaks it; the `impl` that reads an open enum is
  `#[rustfmt::skip]`, and a TypeScript line nested deeper than that, or
  named beyond ASCII, is under `// prettier-ignore`. A number is written
  as Prettier writes one, `2.50` as `2.5` and `1E+05` as `1e5`.
- Two names of a schema that the language writes alike (`pet-owner` and
  `petOwner`) are a `Collided`, thrown with every such two. With
  `{ numbered: true }` the second takes the first number from 2 that frees
  it, for a schema you read and cannot change.
- With `{ open: true }` the types hold what a later version of the schema may
  say: a closed set of strings any other string, `_Unrecognised`, and a tagged
  union a value of any other tag (`ShapeUnrecognised`). A comparison with a
  string the type names narrows as it does in a closed one. An untagged union
  is opened only where each option has a key of its own.
- With `{ shapes: true }` PHP is one file, `Shapes.php`, whose interface
  carries a `@phpstan-type` for each type, as the array `json_decode` makes of
  its JSON, for a client that builds no object. Python is a `TypedDict` for
  each object, as `json.loads` makes its dict.
- What the model marks as a secret (`Schema.readAll` takes the keyword) is in
  no printed form of a type: a `_Secret` in Rust and TypeScript, and a field
  no `repr`, `var_dump` or `print_r` shows in Python and PHP. Shapes would
  print it, and are refused as `Shown`.
- With `{ shapesWithSecrets: true }` Python's shapes are written all the same,
  each with a doc that says what not to print. `_HIDDEN` beside them has the
  paths of the secrets in each type by its name, and `_redacted(name, value)`
  is a copy to print, with `[REDACTED]` in place of each.
- `_hiding(name, value)` beside them is the value as a dict that prints without
  its secrets, in a log or an exception too, and is read, compared and written
  as JSON as it is. What is read out of it, and `dict(held)`, prints whole.
- Both hide a marked member by its name too, wherever it turns up in the value.
- TypeScript's types are gone when the code runs, so what reads the JSON makes
  a `_Secret` of each value a type says is one, and names such a field in an
  error without its value. `JSON.stringify` writes
  `[REDACTED]` for it, and `_exposed(value)` is the value to send.
- With `{ defaults: true }` a field that may be left out is what its schema's
  `default` says, where its type holds that: in the code of Rust, Python and
  PHP, and as `@default` in the doc of TypeScript.
- For Rust, `{ singleOption: true }` writes one `Option` for a field that may
  be left out or null, and `{ fieldsInPlace: true }` the fields of a tagged
  union's variant in the variant.
- A description is written through `inert`. With `{ liveMarkdown: true }` it
  is written as its schema has it, for a schema the caller vouches for: a
  line from `@` is a tag, and a block of code is one again, but in Rust:
  there a fence's marks are written as text and no line stays indented,
  so `cargo test` runs none.
- `names(model, language)` maps each type of the model, by its name there,
  to the name the language writes it by (`body-setup` is `BodySetup`).
  `objects(model, language, name)` lists the name of each object a value of
  the type `name` may be: a struct or a tagged union, and each option of a
  union, once. It answers `undefined` where a value may be something else.
- `Opened.of(model)` tells which parts of a model `{ open: true }` opens, for
  what reads a value by the model, as a client in TypeScript does. Its
  `holdsAny(type)` says whether a closed set of strings holds any string,
  and its `known(shape)` what an opened union tells its values apart by.
  Each is asked of a part of that model itself, not of one that is equal.
- `WIDTHS` lists each `format` that names how wide a whole number is, with
  the Rust type a number of it is held in (`int32` and `i32`).

```ts
import { Schema } from '@nightworksio/lunarlight-schema';
import { Generator } from '@nightworksio/lunarlight-codegen';

const model = Schema.read('{"type":"object","properties":{"name":{"type":"string"}}}').model();
new Generator('typescript', { root: 'Pet' }).files(model);
// [{ path: 'index.ts', … }, { path: 'pet.ts', text: '… export interface Pet {\n  name?: string;\n}\n' }]
```

A text that holds half of a character, a surrogate without its pair, is
refused with a `HalfCharacter`, a `TypeError`, since the Rust crate takes text
and nothing else; a name reads code units, and one beyond ASCII parts two
words. The answers are those of `vectors/codegen/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
