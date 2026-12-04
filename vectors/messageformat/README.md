# The `messageformat` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the plural rules from `locales.txt` in
`crates/lunarlight-messageformat/data/`, whose README says what it holds.

`input` has one key that says what is asked. `syntax` stands beside it when that
is about messages: `mf1` or `mf2`.

| Key | What it has | The answer |
|-----|-------------|------------|
| `parse` | Messages. | `true`, or the errors of each message, under it. An error is its kind and its place. |
| `arguments` | Messages. | The arguments of each message, under it: by name, the kinds it is taken for and its place. |
| `check` | Messages, under each locale. | The findings of each message, under it. A finding is its kind, the name it is about, and its place. |
| `compare` | Translations, under each source. | The findings of each translation, under it. |
| `cardinal`, `ordinal` | Numbers, under each locale. | The plural category of each number, under it. |

A place is the first byte of the message in UTF-8, and the one after the last.

The files in `plural/` are the samples CLDR gives of its own rules, under the
[Unicode License V3](../../crates/lunarlight-messageformat/data/LICENSE.txt).
