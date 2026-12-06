# The `locale` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the registry from the files in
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

| `likely` | A tag. | `maximize` and `minimize`, the tag with the subtags CLDR finds likely added and taken away, each the tag or `{ "error": "<kind>" }`. Where both are tags, maximizing the one and minimizing the other gives them back. |
| `read` | A language as a system spells it. | `tag`, the tag it reads as, and `written`, that tag in the same spelling. |
| `write` | A tag. | The tag in that spelling. Reading it gives the same tag. |

`available` stands beside `filter`, `lookup` and `accept`: a list of tags.
`base64: true` stands beside `parse`, `accept` or `read` where each text is
the base64 of the bytes asked of, and the answer is under that base64 text:
an implementation reads them with its reader of bytes (in Rust
`Tag::from_bytes`, `AcceptLanguage::read_bytes` and `Spelling::read_bytes`).
A reader of bytes checks the length first, so more than 128 bytes is
`too_long` whatever they hold, and then that they are UTF-8. A header is
not refused for its bytes: an entry that is not UTF-8 is passed over, and
counts towards the first 32.
`spelling` stands beside `read` and `write`, and names the system:

| `spelling` | The system |
|------------|------------|
| `posix` | A POSIX locale name: `pt_BR`, `sr_RS@latin`. |
| `android` | An Android resource qualifier: `pt-rBR`, `b+sr+Latn`. |
| `underscored` | The tag with `_` between its subtags: `zh_Hant_TW`. |

What each reads and refuses is in the documentation of `Spelling`, in
`crates/lunarlight-locale/src/spelling.rs`. `written` differs from the text
read where the case differs, where a POSIX name has a UTF-8 codeset, and where
an Android qualifier in the `b+` form has a shorter form.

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
