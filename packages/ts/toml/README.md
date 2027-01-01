# @nightworksio/lunarlight-toml

A TOML file another program owns, read and edited a value at a time with every
other character as it was, as the Rust crate `lunarlight-toml` edits one: the
same values, at the same bytes, the same text written and the same refusals by
the same names. It needs nothing of Node's and only the bytes, calendar and
lines packages of its version: it runs in a Worker as it does in Node.

```ts
import { Limits, quoted, Toml, TomlError, Value } from '@nightworksio/lunarlight-toml';

const manifest = Toml.read('[package]\nversion = "1.0.0" # bumped by CI\n');
manifest.set(['package', 'version'], Value.text('1.1.0'));
manifest.put(['tool', 'app', 'strict'], Value.bool(true));
manifest.text; // '[package]\nversion = "1.1.0" # bumped by CI\n\n[tool.app]\nstrict = true\n'

manifest.keys([]); // ['package', 'tool']
manifest.span(['package', 'version']); // { start: 20, end: 27 }
quoted('a "b"\n'); // '"a \\"b\\"\\n"'

try {
    Toml.read('port = 80\nport = 81\n', new Limits().bytes(65_536));
} catch (error) {
    if (error instanceof TomlError) {
        error.kind; // duplicate_key
        error.line; // 2
        error.fix?.english; // 'Keep one of the two, or move one into the table it belongs in.'
    }
}
```

- `Toml.read` reads a file's structure as a TOML reader does: its tables,
  keys, strings, arrays and inline tables, a key or a table defined twice
  refused among them. How a number or a date is spelt is not read.
- `get` answers the `Value` at a key path, each step a key of a table or
  the index of an item of an array, from `0`. `keys` names a table's keys
  in the file's order, `len` counts an array's items, and `span` says
  where a value is written, in bytes of the file's UTF-8.
- `set`, `put`, `insert`, `insertAt`, `remove`, `rename`, `push`, `clear`,
  `splice` and `comment` change the file where a person would, and leave
  every other character, its comments and its layout as they were. A text
  of several lines written over one in three quotes, or given a line of its
  own, stays over lines in three quotes.
- A `Value` is text, an integer within 64 bits as a `bigint`, a boolean, a
  list, or a table, written as a section of its own or in braces.
- `quoted` writes any text as a basic string on one line. It escapes what
  such a string cannot hold as it is: `"`, `\` and the control characters
  U+0000 to U+001F and U+007F, by the short escape TOML 1.0 has for it or
  by `\u` and four capital hexadecimal digits. Every other character is
  written as it is. `bare` reads a word written without quotes as the
  boolean or the integer it holds.
- `spelt` says what a word written without quotes is where it is spelt as
  TOML spells one: `bool`, `integer`, `float`, `offset_date_time`,
  `local_date_time`, `local_date` or `local_time`. Reading a file leaves
  that spelling to the program the file is for; `spelling()` holds every
  such value of a file to it, and refuses the first that is none.
- A `TomlError` says its `kind` by the word every language uses, the byte,
  the line and the column it is at, and the key path of its setting. It
  never quotes the file. `TomlError.refused` reads another TOML reader's
  refusal into that place, and `TomlError.setting` places a setting a
  program refuses by a check of its own.
- A file is read within `Limits`, a mebibyte and a hundred thousand lines
  by default, or within anything that says `mostBytes()` and
  `mostLines()`.
