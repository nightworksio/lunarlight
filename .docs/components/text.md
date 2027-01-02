---
goal: Handle languages
---

# Languages, messages and text

Language tags, translated messages, Markdown, what a text is, places in
a text, merges, globs, names and Unicode's tables, each read the same in
every language that ships it.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`locale`](#locale) | language tags, `Accept-Language` and the best match | yes | yes | yes |
| [`said`](#said) | what was said to a person: an id, its arguments and its English | yes | | yes |
| [`textmark`](#textmark) | a name around a text that nothing shows, and the names a page holds | yes | | yes |
| [`messageformat`](#messageformat) | ICU MessageFormat 1 and 2, CLDR plurals, gettext | yes | yes | yes |
| [`catalog`](#catalog) | a crate's messages in a file for each language, checked, and written as code | yes | | |
| [`markdown`](#markdown) | Markdown and MDX with spans, front matter edited in place | yes | | |
| [`prose`](#prose) | whether a text is prose or a token | yes | yes | yes |
| [`lines`](#lines) | a byte offset as a line and a column, and back | yes | | yes |
| [`merge`](#merge) | two maps merged by their keys and two texts by their lines, with the conflicts named | yes | yes | yes |
| [`glob`](#glob) | `*`, `?` and `**` matched in bounded time | yes | yes | yes |
| [`re2`](#re2) | a regular expression written for Go, as the Rust one that matches the same | yes | | |
| [`named`](#named) | an enum written as one name, the name a typo meant, a name's words and case | yes | yes | yes |
| [`unicode`](#unicode) | what Unicode says of a character, from one set of tables | yes | | |

## `locale`

A tag read as BCP 47 defines it, written in its one canonical form,
and matched against the ones you have:

<!-- from: crates/lunarlight-locale/src/accept.rs -->

```rust
use lunarlight_locale::{AcceptLanguage, Tag};

let available: [Tag; 2] = ["en".parse()?, "nl".parse()?];
let accept = AcceptLanguage::read("nl-BE, en;q=0.5");
assert_eq!(accept.lookup(&available), Some(&available[1]));
```

A tag as each platform spells it, POSIX, Android and BCP 47:

<!-- from: crates/lunarlight-locale/src/spelling.rs -->

```rust
use lunarlight_locale::{Spelling, Tag};

let tag = Spelling::Posix.read("sr_RS@latin")?;
assert_eq!(tag.as_str(), "sr-Latn-RS");
assert_eq!(Spelling::Android.write(&tag)?, "b+sr+Latn+RS");
```

<!-- from: bindings/php/tests/LocaleAnswersTest.php -->

```php
$dutch = Tag::parse('nl');

self::assertSame(['Dutch', 'Nederlands'], [$dutch->englishName(), $dutch->ownName()]);
self::assertSame('nl', (string) Tag::named('nederlands'));
self::assertSame([Direction::Ltr, Direction::Rtl], [$dutch->direction(), Tag::parse('he')->direction()]);
self::assertSame('pt_BR', Spelling::Posix->write(Tag::parse('pt-BR')));
```

The words a language addresses its reader with, formally and
informally, found in a text with their bytes:

<!-- from: crates/lunarlight-locale/src/address.rs -->

```rust
use lunarlight_locale::{Address, Tag};

let german = "de".parse::<Tag>()?.addressing().words().expect("German has both");
let marks = german.marks("Haben Sie dein Konto?");
assert_eq!(marks[0].range(), 6..9);
assert_eq!(marks[0].address(), Address::Formal);
assert_eq!(marks[1].word().as_str(), "dein");
```

Also here: `maximize` and `minimize` by CLDR's likely subtags, the
English and own names, the direction a script is written in, and
`shortened`, the tags a lookup falls back through. See the
[crate README](../../crates/lunarlight-locale/README.md),
[the spec](../spec/l1.md) and [`vectors/locale`](../../vectors/locale).

## `said`

What an error or a page says to a person, kept as a message's id and its
arguments beside the English, so that whoever shows it decides the
language last:

<!-- from: crates/lunarlight-said/src/lib.rs -->

```rust
use lunarlight_said::{Message, Says, Whole};

let most = Whole::from(128_u8);
let long = Message::new("acme.name.too_long", format!("the name is longer than {most} bytes"))
    .public("most", most)
    .private("name", "Robert");
assert_eq!(long.to_string(), "the name is longer than 128 bytes");
assert_eq!(
    long.said().json(),
    r#"{"id":"acme.name.too_long","arguments":{"most":128,"name":null}}"#
);
```

An argument is of a closed set of kinds, and a credential is none of
them: no type that holds one converts. Each is public or private, and a
private one is `null` to whoever reads the JSON.

See the [crate README](../../crates/lunarlight-said/README.md) and the
[specification](../spec/l0.md).

## `textmark`

A page shows a sentence, and somebody wants to know which entry of a
catalog it is. The text carries its own name, in characters that are drawn
as nothing:

<!-- from: crates/lunarlight-textmark/src/lib.rs -->

```rust
use lunarlight_textmark::{mark, read};

let marked = mark("Sign in failed", "auth.failed")?;
assert_ne!(marked, "Sign in failed");

let page = format!("Error: {marked}.");
let reading = read(&page);
assert_eq!(reading.plain(), "Error: Sign in failed.");
let [found] = reading.marks() else { unreachable!() };
assert_eq!(found.name(), "auth.failed");
assert_eq!(&reading.plain()[found.plain()], "Sign in failed");
assert!(found.is_whole());
```

Escaping, normalization, a trim and a change of case leave it as it was. A
marker that was cut or changed is a fault, and never another name.

See the [crate README](../../crates/lunarlight-textmark/README.md),
[the spec](../spec/l0-text.md) and
[`vectors/textmark`](../../vectors/textmark).

## `messageformat`

MF1 and MF2 through one syntax tree, written with CLDR's plural rules:

<!-- from: crates/lunarlight-messageformat/src/format.rs -->

```rust
use lunarlight_messageformat::{Arguments, Formatter, Message, Syntax};

let text = "{n, plural, one {# bestand} other {# bestanden}}";
let message = Message::parse(text, Syntax::One).unwrap();
let formatter = Formatter::new("nl".parse()?);
let written = formatter.format(&message, &Arguments::new().with("n", 2));
assert_eq!(written.to_string(), "2 bestanden");
```

A translation checked against its source, so `%s` in place of `%d` is
found before it ships:

<!-- from: crates/lunarlight-messageformat/src/placeholder/compare.rs -->

```rust
use lunarlight_messageformat::placeholder::{self, MismatchKind};

let source = placeholder::printf("%s has %d files")?;
let translation = placeholder::printf("%2$d bestanden van %1$s")?;
assert!(placeholder::compare(&source, &translation).is_empty());

let wrong = placeholder::printf("%s heeft %s bestanden")?;
let found = placeholder::compare(&source, &wrong);
assert_eq!(found[0].kind, MismatchKind::OtherConversion);
assert_eq!(found[0].span, 9..11);
```

<!-- from: bindings/php/tests/MessageFormatAnswersTest.php -->

```php
$formatted = new Formatter('en', false)->format(Message::parse('Hello {$name}, {$count} left'), [
    'name' => 'Ada',
    'count' => 42,
]);

self::assertSame(['Hello Ada, 42 left', []], [(string) $formatted, $formatted->errors()]);
```

A value the message did not get is written as its fallback, and said as
an error with its place:

<!-- from: packages/ts/messageformat/test/formatter.test.ts -->

```ts
const formatted = new Formatter('en').format(Message.parse('Hi {$name} {#b}{$gone}{/b}'), {
    name: 'Ana',
});
expect(formatted.toString()).toBe(`Hi ${FSI}Ana${PDI} ${FSI}{$gone}${PDI}`);
```

Also here: `PluralRules` with CLDR's samples, gettext's `Plural-Forms`
read and mapped to CLDR's categories, `Pseudo`, which writes a message of
MF1, MF2 or Laravel as a pseudo-localised one, and a text of any other
syntax around the placeholders its caller found, and, in Rust alone, the
placeholders of `printf`, Python, Android, Apple, i18next and others
compared.

See the [crate README](../../crates/lunarlight-messageformat/README.md),
[the spec](../spec/l2-text.md) and
[`vectors/messageformat`](../../vectors/messageformat).

## `catalog`

A crate's messages in TOML files, one for each language, and everything
that is wrong with them or left to translate:

<!-- from: crates/lunarlight-catalog/src/catalog.rs -->

```rust
use lunarlight_catalog::{Catalog, Limits};

let catalog = Catalog::read(
    [
        ("catalog.toml", "prefix = \"acme\""),
        ("en.toml", "[closed]\nnote = \"On the door.\"\nmessage = \"it is closed\""),
        ("nl.toml", "[closed]\nmessage = \"gesloten\"\nstate = \"draft\"\nsource = \"0\""),
    ],
    Limits::new(),
)?;
assert_eq!(catalog.messages()[0].id(), "closed");
let found: Vec<_> = lunarlight_catalog::check(&catalog)
    .iter()
    .map(ToString::to_string)
    .collect();
assert_eq!(
    found,
    [
        "nl.toml: acme.closed: the English was reworded after it was translated; its source is 858ab065acb4faaf",
        "nl.toml: acme.closed: no reader of the language has approved it",
    ]
);
```

Each message is one of Unicode MessageFormat 2, with a note for whoever
translates it and a kind for each argument. A translation says how far it
is and which English it was made from, so one made from older words is
found.

With its `generate` feature, `Catalog::code` writes the functions that say
the messages in English over [`said`](#said), in Rust and in TypeScript.

`Catalogs` puts what was said into its reader's language: a draft, a stale
translation and a missing one are shown in English, and the answer says
which language it is in.

See the [crate README](../../crates/lunarlight-catalog/README.md) and the
[specification](../spec/l2-text.md).

## `markdown`

Markdown and MDX read with the bytes every node is written in, so a tool
that translates or fixes a link replaces one part and leaves the rest:

<!-- from: crates/lunarlight-markdown/src/lib.rs -->

```rust
use lunarlight_markdown::{Options, parse};

let text = "---\ntitle: Hello\n---\n# Hello *world*\n";
let options = Options::new().gfm().front_matter();
let document = parse(text, &options)?;
let heading = document.tree().children().and_then(|blocks| blocks.first());
let at = heading.and_then(|heading| heading.position()).map(|at| at.start.offset);
assert_eq!(at, Some(21));

let front = document.front_matter().expect("it has front matter");
let fields = front.fields(text, &options)?;
assert_eq!(fields[0].value(), "Hello");
let changed = front.set(text, &["title"], "Hallo: wereld", &options)?;
assert_eq!(changed, "---\ntitle: 'Hallo: wereld'\n---\n# Hello *world*\n");
```

Its `chat` module writes Markdown in the markup a chat service reads.
See the
[crate README](../../crates/lunarlight-markdown/README.md) and
[the spec](../spec/l2-text.md).

## `prose`

Whether a text is written for a person or for a machine: a URL, a path,
an identifier, class names, a number, a pattern. The first kind that
fits is the answer:

<!-- from: crates/lunarlight-prose/src/lib.rs -->

```rust
use lunarlight_prose::{Kind, PatternKind, Style, Thresholds, kind};

let thresholds = Thresholds::new();
assert_eq!(kind("Save changes", &thresholds), Kind::Prose);
assert_eq!(kind("https://example.com/a", &thresholds), Kind::Url);
assert_eq!(kind("user_id", &thresholds), Kind::Identifier(Style::Snake));
assert_eq!(kind("yyyy-MM-dd", &thresholds), Kind::Pattern(PatternKind::Date));
assert_eq!(kind("#ff8800", &thresholds), Kind::Color);
assert_eq!(kind("0xFF", &thresholds), Kind::Number);
assert_eq!(kind("x", &thresholds), Kind::Other);
```

A text that fits no token is prose where it has enough letters and
words, which `Thresholds` sets, and `Other` where it has not. Only the
first 16 KiB of a text are read.

See the [crate README](../../crates/lunarlight-prose/README.md),
[the spec](../spec/l2-text.md) and [`vectors/prose`](../../vectors/prose).

## `lines`

A place as a line and a column, in characters, bytes or UTF-16 units,
with `\r\n` one line end:

<!-- from: crates/lunarlight-lines/src/lib.rs -->

```rust
use lunarlight_lines::{Lines, Position, Unit};

let lines = Lines::new("first\r\nsecond é line\rthird");
let at = lines.text().find("line").unwrap_or_default();
assert_eq!(lines.line_of(at), 2);
assert_eq!(lines.position(at, Unit::Char), Ok(Position::new(2, 10)));
assert_eq!(lines.position(at, Unit::Byte), Ok(Position::new(2, 11)));
assert_eq!(lines.offset(Position::new(2, 10), Unit::Char), Ok(at));
assert_eq!(lines.line(3).map(|line| line.content), Some(22..27));
```

See the [crate README](../../crates/lunarlight-lines/README.md) and
[the spec](../spec/l0-text.md).

## `merge`

Two copies changed apart are made one again over what both started
from. What one side changed is taken, and what both changed to something
else is a conflict, written between `git`'s markers.

<!-- from: crates/lunarlight-merge/src/lib.rs -->

```rust
use std::collections::BTreeMap;

use lunarlight_merge::{Equal, Markers, TextOptions, merge, merge_text};

let base = BTreeMap::from([("host", "a.example"), ("port", "80")]);
let ours = BTreeMap::from([("host", "b.example"), ("port", "80")]);
let theirs = BTreeMap::from([("host", "a.example"), ("port", "443")]);
let merged = merge(&base, &ours, &theirs, &Equal);
assert!(merged.is_clean());
assert_eq!(merged.merged, BTreeMap::from([("host", "b.example"), ("port", "443")]));

let merged = merge_text("a\nb\n", "a\nours\n", "a\ntheirs\n", &TextOptions::new()).unwrap();
assert_eq!(
    merged.written(&Markers::new("HEAD", "incoming")),
    "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> incoming\n"
);
```

<!-- from: bindings/php/tests/MergeClassesTest.php -->

```php
$merged = Keyed::merge(
    ['edited' => 'a', 'ours-gone' => 'b', 'theirs-gone' => 'c'],
    ['added' => ['x'], 'edited' => 'x', 'theirs-gone' => 'x'],
    ['added' => ['y'], 'edited' => 'y', 'ours-gone' => 'y'],
);
```

<!-- from: packages/ts/merge/test/merge.test.ts -->

```ts
const merged = mergeText('a\nb\nc\n', 'A\nb\nc\n', 'a\nb\nC\n');
expect(merged.hunks()).toEqual([clean('A\nb\nC\n')]);
expect([merged.clean, merged.text()]).toEqual([true, 'A\nb\nC\n']);
```

A key both sides changed to values that are not the same is left out of
the merged map and named as a conflict of its kind. Texts past the
`Limits` are refused, and nothing coarser is tried. See the
[crate README](../../crates/lunarlight-merge/README.md),
[the spec](../spec/l1.md) and [`vectors/merge`](../../vectors/merge).

## `glob`

`*`, `?` and `**` over paths, matched in time bounded by the path, with
named slots a caller fills:

<!-- from: crates/lunarlight-glob/src/lib.rs -->

```rust
use lunarlight_glob::{Candidate, Glob, Options};

let rust = Glob::new("src/**/*.rs")?;
assert!(rust.matches("src/lib.rs"));
assert!(rust.matches("src/glob/tests.rs"));
assert!(!rust.matches("tests/vectors.rs"));
assert_eq!(rust.base(), "src");
```

<!-- from: bindings/php/tests/GlobClassesTest.php -->

```php
$rust = new Glob('src/**/*.rs');
self::assertSame('src/**/*.rs', (string) $rust);
self::assertSame('src', $rust->base());
```

See the [crate README](../../crates/lunarlight-glob/README.md),
[the spec](../spec/l0.md) and [`vectors/glob`](../../vectors/glob).

## `re2`

A regular expression in the syntax of Go's `regexp`, written as the
expression of the `regex` crate that matches the same text, for a file or
a query whose author tested it against a program in Go:

<!-- from: crates/lunarlight-re2/src/lib.rs -->

```rust
use lunarlight_re2::rust;
use regex::Regex;

// A label's matcher is anchored at both ends.
let written = rust(r"^(?:\d{3}|[a[]+)$")?;
let expression = Regex::new(&written)?;
assert!(expression.is_match("404"));
assert!(expression.is_match("[a"));
assert!(!expression.is_match("٣٣٣"));
```

What Go refuses is refused with Go's words. The bounds on what it compiles
to are set where you compile it. See the
[crate README](../../crates/lunarlight-re2/README.md) and
[the spec](../spec/l1-formats.md).

## `named`

A closed set of values written as one name each, the same in every
language, the known name a misspelt one most likely meant, and a name
held to an alphabet and a bound:

<!-- from: crates/lunarlight-named/src/lib.rs -->

```rust
use lunarlight_named::{Budget, nearest};

let known = ["newCode", "trees", "uncovered"];
assert_eq!(nearest("newcode", known, Budget::STANDARD), Some("newCode"));
assert_eq!(nearest("tress", known, Budget::STANDARD), Some("trees"));
assert_eq!(nearest("workers", known, Budget::STANDARD), None);
```

See the [crate README](../../crates/lunarlight-named/README.md),
[the spec](../spec/l0.md) and [`vectors/named`](../../vectors/named).

## `unicode`

What Unicode says of a character, at one version of Unicode for every
component that asks: whether it is a letter, a small letter, a number,
white space, a combining mark or of a word, a capital's small letter,
where a grapheme cluster ends, the columns a text takes in a terminal,
the properties IDNA's rules read, and UTS #46's mapping.

<!-- from: crates/lunarlight-unicode/src/lib.rs -->

```rust
use lunarlight_unicode::{columns, grapheme, idna, is_alphabetic, is_mark, uts46};

assert!(is_alphabetic('é') && !is_alphabetic('\u{301}'));
assert!(is_mark('\u{301}') && !is_mark('e'));
assert_eq!(grapheme::count("e\u{301}🇳🇱"), 2);
assert_eq!(columns("e\u{301}名"), 3);
assert_eq!(idna::Tables::get().composed('e', '\u{301}'), Some('\u{e9}'));
assert_eq!(uts46::Mapping::get().status('A'), uts46::Status::Mapped(&['a']));
```

`secret`, `codegen`, `idna` and `locale` read characters through it. See the
[crate README](../../crates/lunarlight-unicode/README.md) and
[the spec](../spec/l0-text.md).
