# lunarlight-facts

Layer 2, engines: facts about source code, read by a real parser per
language and answered in one model.

A tool that looks for text nobody translated, for calls a layer may not
make, or for the keys a file returns, needs to know what the code says
and where. A search through the text finds the same words in comments and
misses what is written another way. Here the language's own parser reads
the source, and `Facts` is what it found, in the same shape for every
language.

```rust
use lunarlight_facts::{Position, php};

let facts = php::read("<h1>Cart</h1>\n<?= __('cart.title') ?> <?= 'Pay' ?>");

// Text that reaches the reader and that no call has translated.
let shown = facts.strings.iter().filter(|text| text.position == Position::Output);
let found: Vec<_> = shown.map(|text| (text.text.value(), text.at.position.line)).collect();
assert_eq!(found, [(Some("Cart"), 1), (Some("Pay"), 2)]);
```

## What is here, and what is not

- `Facts`: declarations with the parameters of each function, calls,
  attributes, string literals with what they are there for, what is
  returned and thrown, the names that are given values, imports, and
  comments with the declaration each is in. A value that is a parameter
  says which one. Each has its exact bytes, so a source can be edited
  and everything between two facts copied as it stands.
- `Lookup`, for a caller that looks facts up many times: the call a
  `Value` is, the literals inside one, and the binding of a name that
  holds where a call is made, each found without a scan of every fact.
  `Facts::around` names the declarations around a fact, from the
  innermost out.
- `Facts::directives`: what each directive of a tool in the comments
  covers, `// lint-ignore-next-line` or a region from a disable to its
  enable, and the `Fact` it is on. One that covers nothing says so. A
  JSX comment in its braces alone on a line covers the next.
- One module per parser, each behind a feature of the same name: `php`,
  `rust`, `script` for TypeScript, JavaScript and Vue, and `blade`
  for Laravel's templates, whose PHP the PHP parser reads. The HTML of a
  PHP file, a Blade template and a Vue component is read for its
  elements, its comments and its text. A source with errors answers with
  what could be read, and the errors.
- The language's own tree, for what the model leaves out. It ties a caller
  to the parser's version, which the model does not.
- Rust's parser keeps the text of every source it reads for as long as the
  thread lives. A program that reads without end calls `rust::forget` now
  and then, when it holds no tree.
- No files. The caller reads them, so this runs in a Worker too.
- No rules and no types. What a fact means is the caller's question, and
  what a name resolves to follows from the imports.

## Credentials

Source code holds passwords it should not. The `Debug` of a `Text`
writes how long it is and never what it says, and nothing here serialises.

A parser's words in an `Error` may quote the source, so they are held as
another system's words are, in `lunarlight-secret`'s `Quoted`: what reads as
a credential is withheld in `Debug` and `Display` alike.

With the `problem` feature, which is off by default, an `Error` explains
itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
