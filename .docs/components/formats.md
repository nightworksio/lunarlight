---
goal: Read and write files
---

# Formats

Readers that know where each value sits in the text, so a file kept by
hand is changed by replacing a value's bytes and leaving every other byte,
comments included. Every reader is bounded, and its errors say where,
never what.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`json`](#json) | JSON read with spans, edited in place, canonical, JSON Pointer, JSON-RPC | yes | yes | yes |
| [`yaml`](#yaml) | YAML read with spans and edited in place, alias bombs refused | yes | yes | yes |
| [`toml`](#toml) | TOML read with spans and edited in place, and its strings written one way | yes | yes | yes |
| [`wrangler`](#wrangler) | a Worker's Wrangler file read for its name, its crons, its bindings and its environments | yes | | |
| [`xml`](#xml) | XML and HTML read with spans, escaped one way | yes | | yes |
| [`csv`](#csv) | CSV read and written, with the spreadsheet guard | yes | yes | yes |
| [`config`](#config) | `.env`, INI, TOML and PHP arrays edited in place, a value at a path of any format, regions of others' files | yes | yes | yes |
| [`gitconfig`](#gitconfig) | git's config read as git reads it | yes | | |
| [`tar`](#tar) | tar archives read within limits, no path let out, no link followed, and written | yes | | |
| [`gzip`](#gzip) | gzip read within bounds on size and ratio and written, whole or in pieces | yes | | |
| [`schema`](#schema) | JSON Schema 2020-12 checks and a model of its types | yes | | yes |
| [`typed`](#typed) | a type with its JSON Schema beside it, and the types that names | yes | | |
| [`codegen`](#codegen) | names, literals and code written for each language | yes | yes | yes |
| [`cbor`](#cbor) | CBOR in the one form CTAP2 writes | yes | yes | yes |
| [`units`](#units) | sizes and lengths of time, read and written | yes | yes | yes |
| [`number`](#number) | a double cut to a whole number and back, exactly | yes | | |
| [`bytes`](#bytes) | a bounded reader of binary fields | yes | | yes |
| [`encoding`](#encoding) | base64, hexadecimal and percent-encoding, each in one place | yes | | yes |

## `json`

<!-- from: crates/lunarlight-json/src/lib.rs -->

```rust
use lunarlight_json::{New, Options, Step, parse};

let text = "{\n  \"greeting\": \"Hello\",\n  \"farewell\": \"Bye\"\n}\n";
let document = parse(text, &Options::new())?;
let greeting = document.find(&[Step::Key("greeting")]).expect("it is there");
assert_eq!(greeting.span(), 16..23);
assert_eq!(greeting.as_str(), Some("Hello"));

let edits = document.set(&[Step::Key("greeting")], &New::String("Hallo"))?;
assert_eq!(
    edits.apply(text)?,
    "{\n  \"greeting\": \"Hallo\",\n  \"farewell\": \"Bye\"\n}\n"
);
```

A `Session` makes several edits on one text, each planned on what the
one before left. It reads the text once, so a long run of edits takes
time in proportion to the text and the edits. It holds about what the
text is: past four times as many bytes, it reads its text again and
wipes the rest, which a caller may turn off:

<!-- from: bindings/php/tests/JsonClassesTest.php -->

```php
$session = new Session('{}', null, new Layout(4));
self::assertTrue($session->edits()->isEmpty());
$session->put(['a', 'b'], NewValue::string('c'));
self::assertSame('{}', $session->original());
self::assertSame("{\n    \"a\": {\n        \"b\": \"c\"\n    }\n}", $session->text());
```

Also here: `canonical` (RFC 8785), `Pointer` (RFC 6901), `quoted`, a
number read as a `duration`, and `rpc`, JSON-RPC calls and answers. A
key given twice is refused, and so is a text past its depth or its
bytes. See the [crate README](../../crates/lunarlight-json/README.md),
[the spec](../spec/l1-formats.md) and [`vectors/json`](../../vectors/json).

## `yaml`

YAML 1.2 for configuration: `on` is a key, not a boolean, and anchors
that grow past a bound are refused before they are expanded.

<!-- from: crates/lunarlight-yaml/src/lib.rs -->

```rust
use lunarlight_yaml::{Options, Scalar, Yaml};

let text = "# Where the service is reached.\nservice:\n  url: http://a:80 # inside\n";
let mut yaml = Yaml::read(text, &Options::new())?;
yaml.set(&["service", "url"], Scalar::Text("http://b:80"))?;
assert_eq!(yaml.text(), "# Where the service is reached.\nservice:\n  url: http://b:80 # inside\n");
yaml.put(&["service", "port"], Scalar::Integer(80))?;
assert!(yaml.text().ends_with("  url: http://b:80 # inside\n  port: 80\n"));
```

A `Yaml` is read once and keeps its document between edits, so an edit
reads only the text it writes. `push`, `insert_at` and `remove_at` add an
item to a sequence and take one out in the same way, with every comment
around it kept. `put_at` puts a key before the member at an index.

Each writes a `Scalar`, a text with its tag among them, or a `Tree`, a
sequence or a mapping of values, laid out as the text lays out its own.
An item pushed where a key has no value yet makes it a sequence.

<!-- from: packages/ts/yaml/test/file.test.ts -->

```ts
const text = '# kept\nhosts:\n  - a\nport: 80\n';
const file = Yaml.read(text);
file.set(['port'], 81n);
file.push(['hosts'], 'b');
file.insertAt(['hosts'], 0, 'z');
file.removeAt(['hosts'], 1);
file.put(['service', 'url'], 'http://b');
```

See the [crate README](../../crates/lunarlight-yaml/README.md),
[the spec](../spec/l1-formats.md) and [`vectors/yaml`](../../vectors/yaml).

## `toml`

A TOML file another program owns, changed a value at a time with its
comments and its layout kept. It says where each value is written, and
writes a string one way.

<!-- from: crates/lunarlight-toml/src/lib.rs -->

```rust
use lunarlight_toml::{Error, Kind, Limits, Reason, Toml, Value};

let written = "[package]\nversion = \"1.0.0\" # bumped by CI\n";
let mut manifest = Toml::read(written, Limits::new())?;
manifest.set(&["package", "version"], &Value::Text("1.1.0".to_owned()))?;
manifest.put(&["tool", "app", "strict"], &Value::Bool(true))?;
assert_eq!(
    manifest.text(),
    "[package]\nversion = \"1.1.0\" # bumped by CI\n\n[tool.app]\nstrict = true\n",
);
```

<!-- from: packages/ts/toml/test/crate.test.ts -->

```ts
const file = Toml.read(FILE);
file.set(['title'], Value.text('abc'));
expect(file.span(['title'])).toEqual({ start: 8, end: 13 });
```

In PHP the extension edits it under `Lunarlight\Toml\`:

<!-- from: bindings/php/tests/TomlClassesTest.php -->

```php
$file = Toml::read(self::FILE);
$file->set(['server', 'port'], Value::integer(81));
$file->put(['server', 'host'], Value::text('h'));
```

See the [crate README](../../crates/lunarlight-toml/README.md),
[the spec](../spec/l1-formats.md) and [`vectors/toml`](../../vectors/toml).

## `wrangler`

A Worker's wrangler.toml, wrangler.json or wrangler.jsonc, read for what
it deploys, so that a check of the deployment holds the Worker's crons
and bindings to the file:

<!-- from: crates/lunarlight-wrangler/src/lib.rs -->

```rust
let deployed = file.deployment();
assert_eq!(deployed.worker(), Some("notes"));
assert_eq!(deployed.untriggered(&["0 3 * * *", "*/5 * * * *"]), ["*/5 * * * *"]);
```

An environment of `env` inherits the triggers, the assets and a name, and
no other binding. `Binding::class` is the class of a Durable Object or a
Workflow, and `Deployment::var` the text of one variable by its name. A key
the crate does not read is passed over. See the
[crate README](../../crates/lunarlight-wrangler/README.md) and
[the spec](../spec/l1-formats.md#l1-lunarlight-wrangler-rust-only).

## `xml`

XML a stranger wrote, and HTML, read into a tree or an event at a time,
with where each part is. No entity is expanded but the five XML has, so
no file reaches outside itself. The bytes are decoded as the document
says:

<!-- from: crates/lunarlight-xml/src/encoding.rs -->

```rust
use lunarlight_xml::{Options, decoding, parse};

let bytes = b"\xFF\xFE<\x00a\x00/\x00>\x00";
let decoded = decoding(1024 * 1024).decode(bytes).unwrap();
let document = parse(decoded.text(), Options::new(128)).unwrap();
assert_eq!(document.root().local(), "a");
```

`Escape` and `HtmlEscape` write text and attribute values. The
TypeScript package carries the HTML reader and `HtmlEscape` alone, which
`jsonld`'s package reads a page with. See the
[crate README](../../crates/lunarlight-xml/README.md) and
[the spec](../spec/l1-formats.md).

## `csv`

A cell that starts with `=`, `+`, `-` or `@` is written behind a `'`, so
a spreadsheet does not run it. A file is read with its delimiter and its
encoding found.

<!-- from: crates/lunarlight-csv/src/lib.rs -->

```rust
use lunarlight_csv::{Delimiter, Reading, Writer, unguarded};

let written = Writer::new().row(["name", "=1+1", "a;b"]);
assert_eq!(written, "name,'=1+1,\"a;b\"\r\n");

let table = Reading::new().read(b"\xEF\xBB\xBFname;amount\r\nCaf\xC3\xA9;-5\r\n").unwrap();
assert_eq!(table.delimiter(), Delimiter::Semicolon);
assert_eq!(table.rows()[1].cells(), ["Café", "-5"]);
assert_eq!(unguarded("'=1+1"), "=1+1");
```

<!-- from: bindings/php/tests/CsvClassesTest.php -->

```php
$table = new Reading()->text("name;city\nAda;\n ; \n");
[$head, $short, $blank] = $table->rows();
```

See the [crate README](../../crates/lunarlight-csv/README.md),
[the spec](../spec/l1-formats.md) and [`vectors/csv`](../../vectors/csv).

## `config`

`.env` as Compose reads it, INI as Qt's settings do, TOML, and a PHP
file that returns an array, each edited in place; a dotted path into any
of them, and into YAML, JSON and XML; and `Regions`, the blocks of another
program's file that are yours.

<!-- from: crates/lunarlight-config/src/lib.rs -->

```rust
let mut manifest = Toml::read("[package]\nversion = \"1.0.0\" # bumped by CI\n", Limits::new())?;
manifest.set(&["package", "version"], &toml::Value::Text("1.1.0".to_owned()))?;
manifest.put(&["tool", "app", "strict"], &toml::Value::Bool(true))?;
assert_eq!(
    manifest.text(),
    "[package]\nversion = \"1.1.0\" # bumped by CI\n\n[tool.app]\nstrict = true\n",
);
```

<!-- from: crates/lunarlight-config/src/lib.rs -->

```rust
let regions = Regions::new("# >>> app: ", "# <<< app: ")?;
let wired = regions.put("other: settings\n", "proxy", "route: /app\n")?;
assert_eq!(regions.within(&wired, "proxy"), Some("route: /app\n"));
assert_eq!(regions.without(&wired, "proxy").as_deref(), Some("other: settings\n"));
```

In PHP a file is an object that is edited in place, and its text asked for
once it is done:

<!-- from: bindings/php/tests/ConfigClassesTest.php -->

```php
$file = Dotenv::read("# The shop\nAPP_ENV=local # or production\nAPP_KEY='a\$b'\nURL=http://\${HOST}\n");
$file->set('APP_ENV', 'production');
$file->put('MAIL_FROM', 'Shop <shop@acme.example>');
```

See the [crate README](../../crates/lunarlight-config/README.md),
[the spec](../spec/l2.md) and [`vectors/config`](../../vectors/config).

## `gitconfig`

Where `origin` points and who commits, with no `git` to run:

<!-- from: crates/lunarlight-gitconfig/src/lib.rs -->

```rust
use lunarlight_gitconfig::{GitConfig, Limits};

let text = "[remote \"origin\"]\n\turl = git@github.com:owner/app.git\n[user]\n\tname = Ada\n";
let config = GitConfig::read(text, Limits::new())?;
let origin = config.remote("origin").expect("a remote");
assert_eq!((origin.host(), origin.path()), ("github.com", "owner/app"));
assert_eq!(config.author().name.as_deref(), Some("Ada"));
```

See the [crate README](../../crates/lunarlight-gitconfig/README.md) and
[the spec](../spec/l1-formats.md).

## `tar`

A stranger's archive, read whole before anything is written. A path that
climbs out, a size the archive does not hold and a header cut short are
each refused by a kind of their own:

<!-- from: crates/lunarlight-tar/src/lib.rs -->

```rust
use lunarlight_tar::{EntryKind, Kind, Limits, read};

// An archive of no entries is the two empty blocks that end one.
let empty = [0_u8; 1024];
assert!(read(&empty, Limits::new())?.is_empty());

// One cut short is refused, and says so by its kind.
let cut = read(&empty[..512], Limits::new()).unwrap_err();
assert_eq!(cut.reason(), Kind::Truncated);
assert_eq!(cut.kind(), "truncated");
assert_eq!(EntryKind::SymbolicLink.name(), "symbolic_link");
```

An archive too large to hold is read by an `Unpacker` and written by a
`Packer`, a piece at a time and with the same answers. Each entry tells
whose it is and when it was changed.

A link is told as a link and never followed. Unpacking below a
directory is [`files-std`](storage.md)'s.

See the [crate README](../../crates/lunarlight-tar/README.md),
[the spec](../spec/l1-archives.md) and [`vectors/tar`](../../vectors/tar).

## `gzip`

A stranger's gzip, read to bytes, whole or as it comes in pieces. What
comes out is bounded before it is made, in size and in how many times
the input it is:

<!-- from: crates/lunarlight-gzip/src/lib.rs -->

```rust
use lunarlight_gzip::{Kind, Limits, read, write};

// "hello", stored as it is, with its CRC-32 and its size after it.
let packed = [
    0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0, 1, 5, 0, 0xfa, 0xff, b'h', b'e', b'l', b'l', b'o',
    0x86, 0xa6, 0x10, 0x36, 5, 0, 0, 0,
];
assert_eq!(read(&packed, Limits::new())?, b"hello");

// A bound on what comes out is held before the bytes are made.
let small = read(&packed, Limits::new().output_bytes(4)).unwrap_err();
assert_eq!(small.reason(), Kind::TooLarge { most: 4 });
assert_eq!((small.kind(), small.at()), ("too_large", 15));

// What is written is read again, and is the same each time.
assert_eq!(read(&write(b"hello"), Limits::new())?, b"hello");
assert_eq!(write(b"hello"), write(b"hello"));
```

Every member's CRC-32 and size are held. A `Packer` writes a stream a
piece at a time. An answer that holds a secret beside what a stranger
chose is not packed, as its length tells how alike the two are.

See the [crate README](../../crates/lunarlight-gzip/README.md),
[the spec](../spec/l1-archives.md) and [`vectors/gzip`](../../vectors/gzip).

## `schema`

JSON Schema 2020-12. A failure names its keyword, its place in the
schema and its span in the document, and a misspelt keyword is refused:

<!-- from: crates/lunarlight-schema/src/lib.rs -->

```rust
use lunarlight_schema::Schema;

let schema = Schema::read(r#"{
    "type": "object",
    "properties": { "age": { "type": "integer", "minimum": 0 } },
    "required": ["age"]
}"#)?;
assert!(schema.check(r#"{"age": 42}"#)?.is_none());

let failure = schema.check(r#"{"age": -1}"#)?.expect("it is off");
assert_eq!(failure.keyword(), "minimum");
assert_eq!(failure.at(), "/properties/age/minimum");
assert_eq!(failure.span(), 8..10);

let refused = Schema::read(r#"{"minimun": 0}"#).expect_err("not a keyword");
assert_eq!(refused.kind(), "untaken");
```

`Schema::model` reads the schema's types, and `compare` says what changed
between two and whether a client breaks. See the
[crate README](../../crates/lunarlight-schema/README.md) and
[the spec](../spec/l1-schemas.md).

## `typed`

A type that says its own name and schema, for whatever reads the type's
JSON or promises some: a route's body, a tool's arguments, a queue's
message.

<!-- from: crates/lunarlight-typed/src/lib.rs -->

```rust
struct Owner;

impl Typed for Owner {
    const NAME: &str = "Owner";
    const SCHEMA: &str = r#"{"type":"object","properties":{"id":{"type":"string"}}}"#;
}
```

`Described` gathers the types a schema names into one document, and refuses
a `format` nobody knows, with the one it most likely meant. The derive of
`lunarlight-moth-derive` writes the `impl` from a struct's fields. See the
[crate README](../../crates/lunarlight-typed/README.md) and
[the spec](../spec/l1-schemas.md).

## `codegen`

What every code generator gets wrong once: a field called `type`, a class
called `List` in PHP, a `*/` in a description, a `$` in a PHP string.

<!-- from: crates/lunarlight-codegen/src/lib.rs -->

```rust
use lunarlight_codegen::{Casing, Language, Place, Style, Writer};

let field = "type";
let name = Language::Rust.identifier(field, Casing::Snake, Place::Member);
assert_eq!(name.as_deref(), Some("r#type"));
```

`Scope` keeps the names of one scope apart, for a generator that names
things after a stranger's texts. It numbers a name that is taken, or
cases a text and reports what is wrong with its name as a typed `ScopeError`:

<!-- from: crates/lunarlight-codegen/src/scope.rs -->

```rust
let mut scope = Scope::new(Language::Rust, Place::Member);
let first = scope.numbered("user_id", Casing::Snake, "user-id")?;
let second = scope.numbered("user_id", Casing::Snake, "userId")?;
assert_eq!((first.name(), second.name()), ("user_id", "user_id_2"));
assert_eq!(second.first(), Some("user-id"));

let refused = scope.reported("user id", Casing::Snake, "user id");
assert_eq!(refused.unwrap_err().first(), Some("user-id"));
let kept = scope.reported("Type", Casing::Snake, "Type");
assert_eq!(kept.unwrap_err().kind(), "reserved");
assert_eq!(scope.reported("a.b", Casing::Snake, "a.b")?.name(), "a_b");
```

A text that is reported and holds a letter, a number or a combining mark
beyond ASCII is refused, with the first such character as `held`: a name
would leave it out, and `café` is not `caf`. Punctuation and spaces
beyond ASCII end a word as a full stop does.

A name is ASCII, and a scope is flat and bounded: 1024 names of 255
bytes, unless `bounded` says otherwise. Names that differ in case alone
are one in PHP's types and functions, and in a scope made by `folded`.

`property` writes a property's name as TypeScript does: bare where that
is the same name, quoted where it is not.

<!-- from: crates/lunarlight-codegen/src/property.rs -->

```rust
use lunarlight_codegen::{Style, property};

let style = Style::default();
assert_eq!(property("userId", style), "userId");
assert_eq!(property("class", style), "class");
assert_eq!(property("user-id", style), "\"user-id\"");
assert_eq!(property("1", style), "\"1\"");
assert_eq!(property("__proto__", style), "[\"__proto__\"]");
```

A `Generator` writes Rust as rustfmt writes it and TypeScript as
Prettier writes it, each with its defaults, so a formatter's `--check`
passes over the files with no second pass. A name as long as a schema
makes it breaks its line where the formatter would.

Two marks say where a formatter is told to leave a line. The `impl`
that reads an open enum in Rust is `#[rustfmt::skip]`. A TypeScript
member or alias nested deeper than the generator lays out, or named
beyond ASCII, is under `// prettier-ignore`.

`inert` writes a stranger's text for a doc comment, where Markdown, a tag
or a test runner would read more in it than its characters. `span`
writes one as inline code.

<!-- from: crates/lunarlight-codegen/src/doc.rs -->

```rust
use lunarlight_codegen::inert;

assert_eq!(inert("See [`exit`]"), "See \\[\\`exit\\`\\]");
assert_eq!(inert("<b>R&D</b>"), "&lt;b&gt;R&amp;D&lt;/b&gt;");
assert_eq!(inert("    exit(1);\n@var int"), "exit(1);\n\\@var int");
assert_eq!(inert("1. first\n# second"), "1\\. first\n\\# second");
```

Hand what it answers to `Writer::doc`, which keeps the comment from being
closed. A span escapes nothing, so it is for a reader of Markdown: a tool
that takes a doc comment as HTML is handed `inert` text.

A generator writes each description through `inert`. Its `live_markdown`
keeps the Markdown instead, for a schema the caller vouches for: a tag
is a tag and a link a link. A block of code is one again, but in Rust,
where rustdoc would run it: there a fence's marks are written as text
and no line stays indented that far.

`Generator` writes a client's types from a `schema` model; Moth's
[contracts](../moth/contracts.md) use it. See the
[crate README](../../crates/lunarlight-codegen/README.md),
[the spec](../spec/l1-schemas.md) and [`vectors/codegen`](../../vectors/codegen).

## `cbor`

The form CTAP2 writes and nothing else: shortest heads, map keys in
order, no tags or floats, so one value has one spelling. Passkeys read
through it. See the [crate README](../../crates/lunarlight-cbor/README.md),
[the spec](../spec/l0.md) and [`vectors/cbor`](../../vectors/cbor).

## `units`

<!-- from: crates/lunarlight-units/src/lib.rs -->

```rust
use lunarlight_units::{Bare, Error, Places, System, read, write};

assert_eq!(write(1_500_000_000, System::Decimal, Places::ONE), "1.5 GB");
assert_eq!(write(1_500_000_000, System::Binary, Places::ONE), "1.4 GiB");
assert_eq!(read("1.5 GB", Bare::Refused), Ok(1_500_000_000));
assert_eq!(read("1.5 GiB", Bare::Refused), Ok(1_610_612_736));
assert_eq!(read("1.5 KB", Bare::Refused), Err(Error::Ambiguous));
assert_eq!(read("10G", Bare::Binary), Ok(10_737_418_240));
```

<!-- from: bindings/php/tests/UnitsClassesTest.php -->

```php
$written = Written::of(1_500_000_000, System::Decimal);
```

`time` reads lengths and rates, `30m`, `14d` and `120/m`. See the
[crate README](../../crates/lunarlight-units/README.md),
[the spec](../spec/l0.md) and [`vectors/units`](../../vectors/units).

## `number`

<!-- from: crates/lunarlight-number/src/lib.rs -->

```rust
use lunarlight_number::{double, whole};

assert_eq!(whole(-2.75), Some(-2));
assert_eq!(whole(1e19), None);
assert_eq!(whole(f64::NAN), None);
assert_eq!(double(-4_294_967_297), -4_294_967_297.0);
assert_eq!(double(9_007_199_254_740_993), 9_007_199_254_740_992.0);
```

See the [crate README](../../crates/lunarlight-number/README.md) and
[the spec](../spec/l0.md).

## `bytes`

<!-- from: crates/lunarlight-bytes/src/lib.rs -->

```rust
use lunarlight_bytes::{Error, Reader};

let mut reader = Reader::new(&[7, 0, 1, 0, 2, 0xaa, 0xbb]);
assert_eq!(reader.byte(), Ok(7));
assert_eq!(reader.u16(), Ok(1));
assert_eq!(reader.counted_u16(), Ok(&[0xaa, 0xbb][..]));
assert_eq!(reader.end(), Ok(()));
assert_eq!(reader.u32(), Err(Error::Short));
```

See the [crate README](../../crates/lunarlight-bytes/README.md) and
[the spec](../spec/l0.md).

## `encoding`

Bytes written as text and read back. Each spelling has a function of its
own name, and a strict reader refuses what its encoder would not write.

<!-- from: crates/lunarlight-encoding/src/lib.rs -->

```rust
use lunarlight_encoding::{decode_base64, decode_hex, encode_base64url, encode_hex};

assert_eq!(encode_hex(b"foo"), "666f6f");
assert_eq!(decode_hex("666F6f").as_deref(), Some(&b"foo"[..]));
assert_eq!(encode_base64url(&[0xfb, 0xff]), "-_8");
assert_eq!(decode_base64("Zm9v").as_deref(), Some(&b"foo"[..]));
// One spelling: a missing pad is another text, and is refused.
assert_eq!(decode_base64("Zg"), None);
```

`crypto` and `http` write and read through it. See the
[crate README](../../crates/lunarlight-encoding/README.md),
[the spec](../spec/l0-text.md) and [`vectors/encoding`](../../vectors/encoding).
