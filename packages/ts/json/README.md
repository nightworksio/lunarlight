# @nightworksio/lunarlight-json

JSON read strictly, as the Rust crate `lunarlight-json` reads it: every value
with the bytes it stands at, a key written twice noticed and never dropped,
and the same refusals by the same names. It needs
`@nightworksio/lunarlight-bytes` and nothing of Node's: it runs in a Worker as
it does in Node.

```ts
import { JsonError, JsonObject, Limits, read } from '@nightworksio/lunarlight-json';

try {
    const answer = read(body, new Limits().bytes(65_536).depth(16));
    if (answer instanceof JsonObject) {
        answer.member('expires_in'); // a JsonNumber, as it is written: "3600"
    }
} catch (error) {
    if (error instanceof JsonError) {
        error.message; // line 1: an object has a key more than once
    }
}
```

- `parse` reads a text into a `Document`: each value a `Node`, with its kind,
  its span in the bytes of its UTF-8, its path and the key it is the value of,
  and each key an object has twice, as the spans of the two.
- `Document.value` and `read` give what the text says: `null`, a bool, a
  string, a `JsonNumber` as it is written, a list, or a `JsonObject`. They
  refuse a text with a key written twice, `repeated`: some readers take the
  first and others the last, so it says two things.
- A `JsonError` names its reason, `kind`, by the word every language uses:
  `end`, `unexpected`, `number`, `escape`, `surrogate`, `control`,
  `trailing`, `too_large`, `too_deep` or `repeated`, with the byte and the
  line it is at. It never quotes the text.
- `quoted` writes a string as JSON, as `JSON.stringify` and the Rust crate's
  canonical form write one: the quote, the backslash and the control
  characters escaped, the rest as it is.
- `NewValue` is a value a caller writes, as the Rust crate's `New` is, and
  `compact` writes it as compact JSON: no space, an object's members in the
  order given, strings as `quoted` writes them, and a number and a raw value
  as they are given. `indented` lays it out over lines, as the Rust crate's
  `New::indented` does and a file is written: each member and element on a
  line of its own, the indent and line end the caller names, `": "` after a
  key. Its JSON shows its kind alone.
- `Pointer.parse` reads a JSON Pointer (RFC 6901) within the same limits,
  refusing one with a `PointerError` that names the byte and never the text;
  its `toString` writes it back escaped, `pointed` resolves one, and
  `pointerOf` names any value.
- `Limits` bound the bytes and the depth read: a megabyte and 128 unless
  `bytes()` or `depth()` sets another, and `mostBytes()` and `mostDepth()`
  answer them.

`JSON.parse` keeps the last of two keys without a word, reads a number as a
double that loses what was written, and says where it stopped in words of its
own. Only JSON is read: no comments, no comma after the last member, no quotes
but `"`.

The answers are those of `vectors/json/parse/`, `quoted/`, `pointer/`,
`compact/`, `indented/` and `duration/`. Editing a
document and its canonical form are the Rust crate's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
