# @nightworksio/lunarlight-yaml

YAML a stranger wrote, read within bounds into the values the core schema of
YAML 1.2 says it holds, as the Rust crate `lunarlight-yaml` reads it: the same
values, at the same bytes, and the same refusals by the same names. It needs
`@nightworksio/lunarlight-shared` and nothing of Node's: it runs in a Worker as
it does in Node.

```ts
import { Limits, Options, read, YamlError } from '@nightworksio/lunarlight-yaml';

const root = read('name: deploy\non: push\nretries: 3\n').root();
root.get('name')?.asString(); // 'deploy'
root.get('on')?.asString(); // 'push', and no boolean
root.get('retries')?.asInteger(); // 3n

try {
    const options = new Options({ limits: new Limits().bytes(65_536).depth(16), values: 10_000 });
    read('a: 1\na: 2\n', options);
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
  not hold, so `1` is `1n` and `1.0` is `1`. Text is written in a `Style`,
  its `style()`, and `textAt(text)` says where its own text starts, past its
  anchor and its tag.
- A scalar written without quotes is what the core schema says it is, and
  nothing else: `yes`, `on`, `1_000` and `2001-12-14` are text. One written
  in quotes or as a block is always text, and a key is always text.
- An alias is the very value its anchor is on, never a copy.
- `Options` bound the number of values, a hundred thousand by default, and
  hold the `Limits` that bound the bytes and the depth, a mebibyte and 64
  deep by default, each set by `bytes()` and `depth()`. Each alias is counted
  as the value it names, so a text whose aliases multiply is refused at the
  first one that passes a bound, and nothing is expanded to find out. Options
  hold their count to be one when they are made, a `RangeError` where it is
  none, and cannot be changed once made.
- A tag is refused, but with `new Options({ tags: true })`, off by default, a tagged scalar
  such as `password: !secret db_password` is read as the text it says, with
  its `tag()` as written: `!secret`, `!!str` or `!<verbatim>`. A tag is not
  followed, so `!!int 5` is the text `5`, and a tag on a sequence or a
  mapping is refused still. A value set over a tagged scalar takes the place
  of its tag, since the tag would make the new value say something else.
- A merge key, `<<` written plainly, is refused, but with
  `new Options({ mergeKeys: 'plain' })` it is the key `<<` it is written as,
  as a reader of YAML 1.2's core schema alone reads it and GitHub reads a
  workflow. Nothing is merged, and a key twice is refused still. `MERGE_KEYS`
  names the ways, `refused` and `plain`, as the Rust crate's `MergeKeys` does.
- `new Options({ quoting: 'yaml_1_1' })` says that a text an edit writes is
  read by YAML 1.1 too, and is quoted for it, as below. `QUOTING` names the
  choices, `core` first.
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

## A value set in a file someone else owns

A `Yaml` is a file read once, with `Yaml.read`, and edited an edit at a
time. It keeps its document between edits, so an edit reads only the text
it writes; `text` is the file as it is, `original` as it was read, and
`get` finds a value of it by a path.

`set` writes a scalar at a path with every other byte of the text as it
was, comments and blank lines among them, and `put` adds the keys on the
way that a block mapping does not have, each in a line of its own after the
mapping's last member, at the column of its keys and with the text's own
line end. A file that holds no document takes a key `put` into it, and
refuses every other edit as `empty`.

```ts
import { Yaml } from '@nightworksio/lunarlight-yaml';

const file = Yaml.read('# Where the service is reached.\nservice:\n  url: http://a:80 # inside\n');
file.set(['service', 'url'], 'http://b:80');
// file.text: '# Where the service is reached.\nservice:\n  url: http://b:80 # inside\n'
file.put(['service', 'port'], 80n);
// file.text: '…  url: http://b:80 # inside\n  port: 80\n'
file.get(['service', 'port'])?.asInteger(); // 80n
```

A step names a key, or an item of a sequence by its index in decimal
digits. A scalar is `null`, a boolean, a `bigint` or a string; a string keeps
the quotes the old value had where they hold it, and is quoted wherever the
core schema would take it for anything else. A value that already says the
same is left as it is.

With the quoting `yaml_1_1`, a string is quoted too where YAML 1.1 reads a
type of its own: `no`, `on`, `1:30`, `1_000`, `2001-12-14`, `=` and the rest.
A plain `no` that is set to `no` is quoted as well.

A string set over a block, `|` or `>` and its lines, is a block of the same
mark at the same column, its chomping indicator saying how the string ends.
Where no block can hold it there, it is quoted.

An array is written as a sequence, and a `Map` or a plain object as a
mapping, of values as deep as they go. In a block each item and each key is
a line, indented as the text indents its own, and the comment beside the
value written over stays beside its key; in brackets they are written in
some of their own. A sequence or a mapping that is there is not written over.

`putAt` puts a key before the member at an index, above its comments, and a
key put under a null, as `a:` with nothing after it is, makes it a mapping.

```ts
import { Options, Tagged, Yaml } from '@nightworksio/lunarlight-yaml';

const app = Yaml.read('name: web\nkeys: none # for now\n', new Options({ tags: true }));
app.set(['keys'], ['a', { id: 'b', token: new Tagged('!secret', 'b_token') }]);
// app.text: 'name: web\nkeys: # for now\n  - a\n  - id: b\n    token: !secret b_token\n'
app.putAt(['image'], 1, 'nginx'); // app.text: 'name: web\nimage: nginx\nkeys: …'
```

A `Tagged` is a text with its tag, written where the options take tags.

A path that names no value is `no_path`, one that steps into a scalar
`mismatch`, one that names a collection `not_scalar`, one that reaches its
value through an alias or an anchor `shared`, a key that would go into a
flow mapping `flow`, and a key added that would be written in more than 1024
characters, which a reader takes for no key on its line, `long_key`.

## An item of a sequence added or taken out

`push` adds an item after a sequence's last, `insertAt` adds one at an
index, and `removeAt` takes one out, in a block or in brackets. A comment
above an item stays above it, and `[]` is left where the last item goes. An
item added where a null is makes it a sequence.

```ts
import { Yaml } from '@nightworksio/lunarlight-yaml';

const hosts = Yaml.read('hosts:\n  - a # the first\n  # Kept.\n  - b\n');
hosts.push(['hosts'], 'c'); // hosts.text: '…  # Kept.\n  - b\n  - c\n'
hosts.removeAt(['hosts'], 0); // hosts.text: 'hosts:\n  # Kept.\n  - b\n  - c\n'
```

The text an edit writes is read again, and held to the old one event for
event, before the file takes it. One that would change any other value, as
where a comment left behind would be read as a line of the block above it,
is refused as `layout`, and nothing is guessed; a refused edit leaves the
file as it was. An item with an anchor in it is `shared`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
