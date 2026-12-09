# @nightworksio/lunarlight-config

Files other programs own, edited a value at a time with every other character
as it was, as the Rust crate `lunarlight-config` edits them: the same values,
the same text written and the same refusals by the same names. It needs
nothing of Node's and only the yaml and bytes packages of its version: it runs
in a Worker as it does in Node.

```ts
import { Dotenv, dotted, get, Marker, Regions, set } from '@nightworksio/lunarlight-config';

const env = Dotenv.read('# Where the stack keeps its data.\nDATA=./data\n');
env.set('TOKEN', '${OTHER}');
env.text; // '# Where the stack keeps its data.\nDATA=./data\nTOKEN="\\${OTHER}"\n'
env.get('TOKEN')?.text; // '${OTHER}', which Compose expands nothing in

get('ini', '[Preferences]\nWebUI\\Port=8080\n', dotted('Preferences.WebUI.Port')); // '8080'
set('yaml', 'service:\n  port: 80 # inside\n', ['service', 'port'], '8080');
// 'service:\n  port: 8080 # inside\n'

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
  with `export` and a space before it or not, a key of ASCII letters,
  digits, `_`, `.` and `-`, values in double quotes with Compose's escapes,
  in single quotes, or bare up to a space and a `#`, quotes over several
  lines, and `$$` for one `$`. A reference such as `${HOME}` is kept as
  written, and `refers` says there is one. A value is set so that Compose
  reads back exactly it and expands nothing.
- `Ini` reads an INI file as Qt's settings do: sections, settings, comments
  after `;` or `#`, a key's groups parted by `\`, and a value wholly in
  double quotes read with `\"` and `\\`. A value is quoted where a reader
  would take it otherwise.
- `get` and `set` reach a value by a dotted path, which `dotted` reads, in
  YAML, INI or `.env` alike, and in YAML a value keeps its kind where the
  new text is of it.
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
  `too_large` or `too_many_lines` with the `limit` passed, `line_break`,
  `key`, `path`, `marks`, `body` or `unclosed`, where a `.env` value would
  close a quote an earlier setting leaves open, or the yaml package's own
  kind. It says
  the byte of UTF-8, `at`, and the line where the file is the reason, and
  never quotes the file.

A file of settings holds credentials: a `Dotenv`, an `Ini`, a value and a
file found to be the caller's keep their text in private fields, which no
inspection or `JSON.stringify` shows. The answers are those of
`vectors/config/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
