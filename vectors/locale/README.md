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
| `filter` | Ranges, likewise. | The list of `available` tags they match. |
| `lookup` | Ranges, likewise. | The best of the `available` tags, or `null`. |
| `accept` | An `Accept-Language` header. | `ranges` and `refused`, two lists of ranges, and `lookup`, the best of the `available` tags or `null`. |

`available` stands beside the last three: a list of tags.

The kinds are `too_long` (over 128 bytes), `malformed`, `repeated` and
`unregistered`. A header is never refused: what cannot be read is passed over,
and so is everything after its first 32 entries, the empty ones counted.
