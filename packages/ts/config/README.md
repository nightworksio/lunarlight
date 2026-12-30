# @nightworksio/lunarlight-config

Files other programs own, edited a value at a time with every other character
as it was, as the Rust crate `lunarlight-config` edits them: the same values,
the same text written and the same refusals by the same names. It needs
nothing of Node's and only the toml, yaml, json, lines, encoding and bytes
packages of its version: it runs in a Worker as it does in Node.

```ts
import {
    Dotenv,
    dotted,
    get,
    Marker,
    Php,
    PhpValue,
    Regions,
    set,
    Toml,
} from '@nightworksio/lunarlight-config';
import { Value as TomlValue } from '@nightworksio/lunarlight-toml';

const env = Dotenv.read('# Where the stack keeps its data.\nDATA=./data\n');
env.put('TOKEN', '${OTHER}');
env.text; // '# Where the stack keeps its data.\nDATA=./data\nTOKEN="\\${OTHER}"\n'
env.get('TOKEN')?.text; // '${OTHER}', which Compose expands nothing in

const manifest = Toml.read('[package]\nversion = "1.0.0" # bumped by CI\n');
manifest.set(['package', 'version'], TomlValue.text('1.1.0'));
manifest.put(['tool', 'app', 'strict'], TomlValue.bool(true));
manifest.text; // '[package]\nversion = "1.1.0" # bumped by CI\n\n[tool.app]\nstrict = true\n'

const lang = Php.read("<?php\n\nreturn [\n    'welcome' => 'Hello',\n];\n");
lang.insert([], 'bye', PhpValue.text('Goodbye'));
lang.text; // "<?php\n\nreturn [\n    'welcome' => 'Hello',\n    'bye' => 'Goodbye',\n];\n"

get('ini', '[Preferences]\nWebUI\\Port=8080\n', dotted('Preferences.WebUI.Port')); // '8080'
set('yaml', 'service:\n  port: 80 # inside\n', ['service', 'port'], '8080');
// 'service:\n  port: 8080 # inside\n'
get('xml', '<config><server name="a"/></config>', dotted('config.server.@name')); // 'a'

const regions = new Regions('# >>> app: ', '# <<< app: ');
const wired = regions.put('other: settings\n', 'proxy', 'route: /app\n');
regions.within(wired, 'proxy'); // 'route: /app\n'
regions.without(wired, 'proxy'); // 'other: settings\n'

const marker = new Marker('# app wrote this; sha256 ');
const written = marker.mark('key: value\n');
marker.check(written).standing; // 'ours'
marker.check(written.replace('value', 'mine')).standing; // 'changed'
```

- `Dotenv` reads an environment file as Docker Compose reads it: `KEY=value`
  with or without a leading `export` and a space, a key of ASCII letters,
  digits, `_`, `.` and `-`, values in double quotes with Compose's escapes,
  in single quotes, or bare up to a space and a `#`, quotes over several
  lines, and `$$` for one `$`. A reference such as `${HOME}` is kept as
  written, and `refers` says there is one. A value is set so that Compose
  reads back exactly it and expands nothing.
- `Ini` reads an INI file as Qt's `QSettings` does: a `;` outside quotes
  starts a comment and a `#` does not; a value in quotes goes on over its
  line end; `\` parts a key's groups, read as `/`, and `%XX` and `%UXXXX`
  are characters; `[General]` holds the keys in no section. A value is an
  `IniValue` of the type Qt reads: text with Qt's escapes, a list where a
  `,` stands outside quotes, `@ByteArray` bytes, `@Rect`, `@Size` and
  `@Point` numbers, `@Invalid()`, and `@Variant` and `@DateTime` streams
  kept as written. A key, a section and a value are written as Qt writes
  them.
- `Toml` is the toml package's file, `@nightworksio/lunarlight-toml`, by
  the names it has here. It reads a TOML file's structure as a TOML reader
  does, a table or a key defined twice refused among it, and keeps the text
  it was read from as `original`. It is read within these `Limits`, and
  what it refuses is a `TomlError`, which `ConfigError.fromToml` makes a
  `ConfigError`. A value is a `TomlValue`: text, an integer within 64 bits
  as a `bigint`, a boolean, a list of them, or a table of them, its keys
  in their order; a float, a date and a time read as none. A table is
  written as a section of its own where a header can open it, `[a.b]`, a
  list of tables as an array of tables, `[[a.b]]`, and in braces anywhere
  else; a `TomlValue.inline` table is in braces wherever it goes,
  `token = { secret = "NAME" }`, and `sectioned` says which of the two the
  file writes a table or an array of tables as. A key added goes where a person would write it: after the
  last line of its table, as a dotted key from the table that makes it, as
  an entry of an inline table, or under a header of its own within the same
  item of every array of tables on its way. Arrays and inline tables nest
  at most `TOML_MOST_DEPTH` deep.
- `Php` reads a PHP file that returns an array, as an application's
  settings and translations are written, and never runs it. A value is a
  `PhpValue`: a string's text, an array of them, or any other expression,
  kept as written, which can be stepped past, taken out or written over and
  is never read as text. A string written over keeps its quotes and the
  escapes that did not change; aligned `=>` stay aligned.

Each of the four is edited with the edits of the json package's
`Session`, which mean what they mean there:

- `set` a value the file has, `put` one with what is missing on the way
  added, `insert` a key the file or its table lacks, `remove` and `rename`;
- in an environment file, `removeLast` the setting of a key that is read, where
  it is set more than once, which brings back the one it hid;
- in TOML and PHP, `insertAt` an index among a table's or an array's
  members;
- in TOML, `push` an item onto
  an array or an array of tables, `clear` a table so that it is filled again
  in its place, `splice` in another file's table or item of an array of
  tables with its own bytes, as a preset is taken over, and `comment` what a
  path names with a line above it.

A key that is missing is refused as `no_path`, a step into a value of another
kind as `mismatch`, and a key added that is there as `key_exists`. Every other
character stays as it was. A PHP value that holds an expression is refused
as `php_expression`.

- `get` and `set` reach a value by a dotted path, which `dotted` reads, in
  YAML, INI, `.env`, TOML, PHP, JSON or XML alike, and in YAML, TOML and JSON
  a value keeps its kind where the new text is of it.
- In XML the first step is the root element's name and each one after it that
  of an element within, as the file writes it. An index after a name picks
  among several, `config.server.1.port`, and a last step `@name` is an
  attribute. What is missing is added after the last element beside it, as
  that one stands. An element that holds elements, a comment or an
  instruction is not written over: it is `not_scalar`, as an array or an
  object of JSON is.
- `Regions` are blocks of another program's file the caller writes and owns,
  found only where both marks are intact.
- `Marker` is the first line of a file the caller writes whole, which
  carries the SHA-256 of every byte of UTF-8 after its `\n`, in lower-case
  hex.
- Every change rewrites one value's characters; a file read and written back
  unchanged is the same text; a line added takes the file's first line end.
  `Limits` bound the bytes of UTF-8 and the lines of a file, a mebibyte and
  a hundred thousand by default, and hold what a YAML file is read within.
- A `ConfigError` names its reason, `kind`, by the word every language uses:
  `too_large`, `too_many_lines` or `too_deep` with the `limit` passed, for a
  file of any format past its bytes, its lines or its depth, which
  `isBound()` tells from a fault, `line_break`,
  `key`, `path`, `no_path`, `mismatch` and `key_exists`, for a path that
  names no value, steps into a value of another kind, or adds a key that
  is there, `marks`, `body`, `nested`, for a list within a list in an
  INI file, or `unclosed`, where a `.env` value would close a quote an
  earlier setting leaves open or an INI line left open would take a new
  key, the yaml package's own kind, the toml package's own name for a TOML
  file or an edit of one it refuses, whose `reason` is `toml`, the
  `TomlReason` of a TOML reader's refusal among them, `toml` and
  `duplicate_key`, the `PhpReason` of a file `Php` refuses, `php` and
  `php_no_array`, whose `reason` is `php`, or the `XmlReason` of an XML
  file, `xml`, `xml_doctype`, `xml_entity`, `xml_no_root` and
  `xml_unwritable`, whose `reason` is `xml`. It says the byte of UTF-8, `at`, the
  `line` and the `column`, in characters on the lines the format reads, where
  the file is the reason, and the `path` of the setting it is about where it
  is about one, as `get` reaches it; and never quotes the file, that path
  included, which the caller shows where it chooses. A TOML refusal carries
  its reason's `fix`, a short sentence that says how the file's author puts
  it right.
- `ConfigError.toml(text, span, message)` reads a TOML reader's refusal of
  a program's own settings, its span of UTF-8 bytes and its words, into
  the line, the column and the key path of the setting there, through
  headers, arrays of tables, dotted and quoted keys, arrays and inline
  tables, as the toml package's `TomlError.refused` reads one.

A file of settings holds credentials: a `Dotenv`, an `Ini`, a `Toml`, a
value and a file found to be the caller's keep their text in private fields,
which no inspection or `JSON.stringify` shows. The answers are those of
`vectors/config/`, and a TOML file's those of `vectors/toml/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
