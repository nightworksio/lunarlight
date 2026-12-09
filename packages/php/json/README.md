# nightworksio/lunarlight-json

JSON read strictly, as the Rust crate `lunarlight-json` reads it: every value
with the bytes it stands at, a key written twice noticed and never dropped,
and the same refusals by the same names. PHP 8.4, and no other package.

```php
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\Limits;

try {
    $answer = Json::read($body, new Limits()->bytes(65_536)->depth(16));
} catch (JsonError $error) {
    echo $error->getMessage(); // line 1: an object has a key more than once
}
$answer->member('expires_in'); // a JsonNumber, as it is written: "3600"
```

- `Json::parse` reads a text into a `Document`: each value a `Node`, with its
  kind, its span in bytes, its path and the key it is the value of, and each
  key an object has twice, as the spans of the two.
- `Document::value` and `Json::read` give what the text says: `null`, a bool,
  a string, a `JsonNumber` as it is written, a list, or a `JsonObject`. They
  refuse a text with a key written twice, `repeated`: some readers take the
  first and others the last, so it says two things.
- A `JsonError` names its reason, `kind`, by the word every language uses:
  `end`, `unexpected`, `number`, `escape`, `surrogate`, `control`,
  `trailing`, `too_large`, `too_deep` or `repeated`, with the byte and the
  line it is at. It never quotes the text.
- `Json::quoted` writes a string as JSON, as `JSON.stringify` and the Rust
  crate's canonical form write one: the quote, the backslash and the control
  characters escaped, the rest as it is.
- `NewValue` is a value a caller writes, as the Rust crate's `New` is, and
  `compact` writes it as compact JSON: no space, an object's members in the
  order given, strings as `Json::quoted` writes them, and a number and a raw
  value as they are given. A dump shows its kind alone.
- `Pointer::parse` reads a JSON Pointer (RFC 6901) within the same limits,
  refusing one with a `PointerError` that names the byte and never the
  text; `written` writes it back escaped, `Document::pointed` resolves one,
  and `Node::pointer` names any value.
- `Limits` bound the bytes and the depth read: a megabyte and 128 unless
  `bytes()` or `depth()` sets another, and `mostBytes()` and `mostDepth()`
  answer them.

PHP's own `json_decode()` keeps the last of two keys without a word, reads a
number as a float that loses what was written, and counts its depth another
way. Only JSON is read: no comments, no comma after the last member, no
quotes but `"`. A byte that is no part of a UTF-8 character is `unexpected`.

The answers are those of `vectors/json/parse/`, `quoted/`, `pointer/` and
`compact/`. Editing a
document and its canonical form are the Rust crate's alone.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
