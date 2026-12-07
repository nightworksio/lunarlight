# nightworksio/lunarlight-yaml

YAML a stranger wrote, read within bounds into the values the core schema of
YAML 1.2 says it holds, as the Rust crate `lunarlight-yaml` reads it: the same
values, at the same bytes, and the same refusals by the same names. PHP 8.4,
and no other package.

```php
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Yaml;
use Lunarlight\Yaml\YamlError;

$root = Yaml::read("name: deploy\non: push\nretries: 3\n")->root();
$root->get('name')?->asString(); // 'deploy'
$root->get('on')?->asString(); // 'push', and no bool
$root->get('retries')?->asInt(); // 3

try {
    Yaml::read("a: 1\na: 2\n", new Limits(bytes: 65_536, depth: 16, values: 10_000));
} catch (YamlError $error) {
    $error->kind; // duplicate_key
    $error->textLine; // 2
}
```

- `Yaml::read` reads the one document of a text into a `Document`, and
  `Yaml::readAll` every document of a stream.
- A `Node` is a value, its `kind` and the byte it starts at. Its `value()`
  is `null`, a bool, an int, a float, a string, a `Sequence` or a
  `Mapping`. An integer is 64 bits, signed, and `1` is an int where `1.0` is
  a float.
- A scalar written without quotes is what the core schema says it is, and
  nothing else: `yes`, `on`, `1_000` and `2001-12-14` are text. One written
  in quotes or as a block is always text, and a key is always text.
- An alias is the very value its anchor is on, never a copy.
- `Limits` bound the bytes, the depth and the number of values: a mebibyte,
  64 deep and a hundred thousand by default. Each alias is counted as the
  value it names, so a text whose aliases multiply is refused at the first
  one that passes a bound, and nothing is expanded to find out.
- A `YamlError` names its reason, `kind`, by the word every language uses:
  `syntax`, `empty`, `documents`, `tag`, `merge_key`, `key`,
  `duplicate_key`, `alias` or `overflow`, and `too_large`, `too_deep`,
  `too_many` or `too_long` with the `limit` passed. It says the byte, `at`,
  and the line, `textLine`, and never quotes the text.

A text is UTF-8: one that is not is `syntax`, at the first byte that is no
part of a character. The syntax is read by a scanner and a parser written
after those of `saphyr-parser`, which the Rust crate reads with, so that a
text that is not YAML is refused at the same byte. Their licence is in
[LICENSE-saphyr-parser.txt](LICENSE-saphyr-parser.txt).

A document may hold a credential: what a document, a node, a key or a
collection holds is kept in a `SensitiveParameterValue`, which no dump,
`var_export` or `json_encode` shows. The answers are those of
`vectors/yaml/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
