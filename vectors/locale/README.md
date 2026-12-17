# The `locale` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the registry and CLDR's data from the files in
`crates/lunarlight-locale/data/`, whose README says what they hold.

`input` has one key that says what is asked, with the list of texts it is asked
of. `expect.ok` is an object with the answer for each text, under that text. The
answer for a text that is refused is `{ "error": "<kind>" }`.

| Key | A text | Its answer |
|-----|--------|------------|
| `parse` | A tag. | The parts of the tag: `tag` is the whole, in its own case, and `language`, `extlang`, `script`, `region`, `variants` (a list), `extensions` and `private_use` are there when the tag has them. |
| `canonical` | A tag. | Its canonical form. Asking for the canonical form of that changes nothing. |
| `validate` | A tag. | `true`. |
| `fallbacks` | Tags, with a comma and a space between them. | The list of tags to look for. |
| `shortened` | Any text. | The text, and what is left of it each time a subtag is dropped from its end, longest first. |
| `filter` | Ranges, likewise. | The list of `available` tags they match. |
| `lookup` | Ranges, likewise. | The best of the `available` tags, or `null`. |
| `accept` | An `Accept-Language` header. | `ranges` and `refused`, two lists of ranges, and `lookup`, the best of the `available` tags or `null`. |
| `names` | A tag. | `english` and `own`, what CLDR calls its language in English and in that language, each a text or `null`. |
| `named` | Any text. | The tag of the language it is the English or the own name of, or `null`. |
| `direction` | A tag. | `ltr` or `rtl`, which way its language is written. |
| `iso_639_1` | Any text. | `true` where it is a code of ISO 639-1, in any case, and `false` otherwise. |

| `likely` | A tag. | `maximize` and `minimize`, the tag with the subtags CLDR finds likely added and taken away, each the tag or `{ "error": "<kind>" }`. Where both are tags, maximizing the one and minimizing the other gives them back. |
| `read` | A language as a system spells it. | `tag`, the tag it reads as, and `written`, that tag in the same spelling. |
| `write` | A tag. | The tag in that spelling. Reading it gives the same tag. |
| `spelled` | A language as any of the systems spells it. | `tag`, the tag it reads as, `spelling`, the system it is told to be written in, and `written`, that tag in that system. |

`available` stands beside `filter`, `lookup` and `accept`: a list of tags.
`base64: true` stands beside `parse`, `accept`, `read` or `spelled` where
each text is the base64 of the bytes asked of, and the answer is under that
base64 text: an implementation reads them with its reader of bytes (in Rust
`Tag::from_bytes`, `AcceptLanguage::read_bytes`, `Spelling::read_bytes` and
`Spelling::read_any_bytes`).

A reader of bytes checks the length first, so more than 128 bytes is
`too_long` whatever they hold, and then that they are UTF-8. A header is not
refused for its bytes: an entry that is not UTF-8 is passed over, and counts
towards the first 32. `spelling` stands beside `read` and `write`, and names
the system:

| `spelling` | The system |
|------------|------------|
| `posix` | A POSIX locale name: `pt_BR`, `sr_RS@latin`. |
| `android` | An Android resource qualifier: `pt-rBR`, `b+sr+Latn`. |
| `underscored` | The tag with `_` between its subtags: `zh_Hant_TW`. |
| `bcp47` | The tag itself, with `-` between its subtags: `zh-Hant-TW`. |

What each reads and refuses is in the documentation of `Spelling`, in
`crates/lunarlight-locale/src/spelling.rs`, and so is how `spelled` tells
the system from the marks only it makes.

A `@` or a `.`, and `C` and `POSIX`, are `posix`'s; a `b+` that opens the
text, or an `r` before a letter in upper case and one more character as its
second subtag, is `android`'s; a `_` is `posix`'s where `posix` reads the
text, and `underscored`'s otherwise, whose refusal is the answer where
neither reads it; anything else is `bcp47`'s.

A text is read by the system told alone. `written` differs from the text
read where the case differs, where a POSIX name has a UTF-8 codeset, and
where an Android qualifier in the `b+` form has a shorter form.

The kinds are `too_long` (over 128 bytes), `not_utf8` (bytes that are not
UTF-8, which only a reader of bytes gives), `malformed`, `repeated`,
`unregistered`, `unspellable`, which a spelling gives for a part that
cannot be said both in a tag and in that system, and `no_likely_subtags`,
which `likely` gives for a language CLDR knows nothing of.

`shortened` takes a text as it is given: it need not be a tag, its case is
kept, and it is never refused. What is left is passed over where its last
subtag is one letter or digit, the opening of an extension or of what is
for private use, which says nothing by itself. An empty subtag, where two
hyphens meet, is dropped like any other.

`likely` follows UTS #35 (Likely Subtags, and Annex C for the canonical
form it starts from), with the data in `crates/lunarlight-locale/data/`.
The variants come out in alphabetical order, and what follows them as it is
written. A header is never refused: what cannot be read is passed over,
and so is everything after its first 32 entries, the empty ones counted.

`names` and `named` read `names.txt`. A tag is made canonical first, as
`canonical` makes it, so `iw` is named as `he` is, and it is named by the
first of its language with its script and region, with its region, with its
script, and alone, that has a name of that kind: `nl-SR` is `Dutch`, and
`pt-BR`, which CLDR names in English and not in Portuguese, is
`Brazilian Portuguese` and `português`.

A tag without a language has no name. `named` folds the text and each name
as the data README says, and answers the key of the one name that folds the
same. The text must be the name and nothing more: spaces around it are not
taken away. `names/cldr` and `named/cldr` are every key and every name,
which `regenerate-cldr.py` writes from CLDR.

`direction` is `rtl` where the script of the tag, or else the one
`likely` adds, is one of the `rtl` line of `likely.txt`, and `ltr`
otherwise, also where no script can be told, as for `x-ours` and for a
language CLDR knows nothing of without a script.

`iso_639_1` reads the `iso-639-1` line of `canonical.txt`. The deprecated
codes, such as `iw`, are not codes of ISO 639-1, though `canonical`
replaces each with one that is.
