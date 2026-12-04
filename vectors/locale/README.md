# The `locale` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the registry from the files in
`crates/lunarlight-locale/data/`, whose README says what they hold.

`input` has one key, which is what is asked.

## Asked of a list of texts

`expect.ok` is an object with the answer for each text, under that text. The
answer for a text that is refused is `{ "error": "<kind>" }`.

| Key | The answer |
|-----|------------|
| `parse` | The parts of the tag: `tag` is the whole, in its own case, and `language`, `extlang`, `script`, `region`, `variants` (a list), `extensions` and `private_use` are there when the tag has them. |
| `canonical` | The canonical form of the tag. Asking for the canonical form of that changes nothing. |
| `validate` | `true`. |

The kinds are `too_long` (over 128 bytes), `malformed`, `repeated` and
`unregistered`.
