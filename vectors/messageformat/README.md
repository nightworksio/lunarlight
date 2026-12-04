# The `messageformat` vectors

What the `input` and the `expect` of a vector in this directory hold. The
format around them is in [`vectors/README.md`](../README.md).

An implementation reads the plural rules from `locales.txt` in
`crates/lunarlight-messageformat/data/`, whose README says what it holds.

`input` has one key that says what is asked.

| Key | What it has | The answer |
|-----|-------------|------------|
| `cardinal`, `ordinal` | Numbers, under each locale. | The plural category of each number, under it. |

The files in `plural/` are the samples CLDR gives of its own rules, under the
[Unicode License V3](../../crates/lunarlight-messageformat/data/LICENSE.txt).
