# @nightworksio/lunarlight-yaml

YAML a stranger wrote, read within bounds into the values the core schema of
YAML 1.2 says it holds, as the Rust crate `lunarlight-yaml` reads it: the same
values, at the same bytes, and the same refusals by the same names. It needs
nothing of Node's and no other package: it runs in a Worker as it does in
Node.

```ts
import { read, YamlError } from '@nightworksio/lunarlight-yaml';

const root = read('name: deploy\non: push\nretries: 3\n').root();
root.get('name')?.asString(); // 'deploy'
root.get('on')?.asString(); // 'push', and no boolean
root.get('retries')?.asInteger(); // 3n

try {
    read('a: 1\na: 2\n');
} catch (error) {
    if (error instanceof YamlError) {
        error.kind; // duplicate_key
        error.line; // 2
    }
}
```

- `read` reads the one document of a text into a `Document`, and `readAll`
  every document of a stream.
- A `Node` is a value and the byte of UTF-8 it starts at. Its `value()` is
  `null`, a boolean, an integer as a `bigint`, a float as a `number`, text,
  a `Sequence` or a `Mapping`. An integer is 64 bits, which a `number` does
  not hold, so `1` is `1n` and `1.0` is `1`.
- A scalar written without quotes is what the core schema says it is, and
  nothing else: `yes`, `on`, `1_000` and `2001-12-14` are text. One written
  in quotes or as a block is always text, and a key is always text.
- An alias is the very value its anchor is on, never a copy.
- `Options` bound the bytes, the depth and the number of values: a
  mebibyte, 64 deep and a hundred thousand by default. Each alias is counted
  as the value it names, so a text whose aliases multiply is refused at the
  first one that passes a bound, and nothing is expanded to find out.
- A `YamlError` names its reason, `kind`, by the word every language uses:
  `syntax`, `empty`, `documents`, `tag`, `merge_key`, `key`,
  `duplicate_key`, `alias` or `overflow`, and `too_large`, `too_deep`,
  `too_many` or `too_long` with the `limit` passed. It says the byte and the
  line, and never quotes the text.

The syntax is read by a scanner and a parser written after those of
`saphyr-parser`, which the Rust crate reads with, so that a text that is not
YAML is refused at the same byte. Their licence is in
[LICENSE-saphyr-parser.txt](LICENSE-saphyr-parser.txt).

A document may hold a credential: what a document, a node, a key or a
collection holds are private fields, which neither an inspector nor
`JSON.stringify` shows. The answers are those of `vectors/yaml/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
