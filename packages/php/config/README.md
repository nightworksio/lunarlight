# nightworksio/lunarlight-config

Files other programs own, edited a value at a time with every other byte as
it was, as the Rust crate `lunarlight-config` edits them: the same values,
the same bytes written and the same refusals by the same names. PHP 8.4, and
the yaml package of its version.

```php
use Lunarlight\Config\Dotenv;
use Lunarlight\Config\Format;
use Lunarlight\Config\Marker;
use Lunarlight\Config\Path;
use Lunarlight\Config\Regions;

$env = Dotenv::read("# Where the stack keeps its data.\nDATA=./data\n");
$env->set('TOKEN', '${OTHER}');
$env->text(); // "# Where the stack keeps its data.\nDATA=./data\nTOKEN=\"\\${OTHER}\"\n"
$env->get('TOKEN')?->text(); // '${OTHER}', which Compose expands nothing in

$qt = "[Preferences]\nWebUI\\Port=8080\n";
Path::get(Format::Ini, $qt, Path::dotted('Preferences.WebUI.Port')); // '8080'
Path::set(Format::Yaml, "service:\n  port: 80 # inside\n", ['service', 'port'], '8080');
// "service:\n  port: 8080 # inside\n"

$regions = new Regions('# >>> app: ', '# <<< app: ');
$wired = $regions->put("other: settings\n", 'proxy', "route: /app\n");
$regions->within($wired, 'proxy'); // "route: /app\n"
$regions->without($wired, 'proxy'); // "other: settings\n"

$marker = new Marker('# app wrote this; sha256 ');
$written = $marker->mark("key: value\n");
$marker->check($written)->standing; // 'ours'
$marker->check(str_replace('value', 'mine', $written))->standing; // 'changed'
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
  `IniValue` of the type Qt reads: text with Qt's escapes, a list where a `,`
  stands outside quotes, `@ByteArray` bytes, `@Rect`, `@Size` and `@Point`
  numbers, `@Invalid()`, and `@Variant` and `@DateTime` streams kept as
  written. A key, a section and a value are written as Qt writes them.
- `Path` reaches a value by a dotted path in YAML, INI or `.env` alike, and
  in YAML a value keeps its kind where the new text is of it.
- `Regions` are blocks of another program's file the caller writes and owns,
  found only where both marks are intact.
- `Marker` is the first line of a file the caller writes whole, which
  carries the SHA-256 of every byte after its `\n`, in lower-case hex.
- Every change rewrites one value's bytes; a file read and written back
  unchanged is the same bytes; a line added takes the file's first line end.
  `Limits` bound the bytes and the lines of a file, a mebibyte and a hundred
  thousand by default, and hold what a YAML file is read within.
- A `ConfigError` names its reason, `kind`, by the word every language uses:
  `too_large` or `too_many_lines` with the `limit` passed, `line_break`,
  `key`, `path`, `marks`, `body`, `nested`, for a list within a list in an
  INI file, `unclosed`, where a `.env` value would close a quote an earlier
  setting leaves open or an INI line left open would take a new key, or
  the yaml package's own kind. It says the byte, `at`, and the line,
  `textLine`, where the file is the reason, and never quotes the file. An
  INI file, or a key, a section or a text to be written into one, that is
  not UTF-8 is refused as `not_utf8`, which no Rust string can be.

A file of settings holds credentials: a `Dotenv`, an `Ini`, a value and a
file found to be the caller's keep their text in a `SensitiveParameterValue`,
which no dump, `var_export` or `json_encode` shows. The answers are those of
`vectors/config/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
