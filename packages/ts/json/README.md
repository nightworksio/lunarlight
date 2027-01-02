# @nightworksio/lunarlight-json

JSON read strictly, as the Rust crate `lunarlight-json` reads it: every value
with the bytes it stands at, a key written twice noticed and never dropped,
and the same refusals by the same names. It needs
`@nightworksio/lunarlight-shared` and nothing of Node's: it runs in a Worker as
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

```ts
import { NewValue, Session } from '@nightworksio/lunarlight-json';

const settings = new Session('{\n    "theme": "dark"\n}\n');
settings.put(['editor', 'font'], NewValue.string('Iosevka'));
settings.insert(['editor'], 'size', NewValue.number('13'));
settings.text(); // "editor" made, then filled, each line indented by four as "theme" is
```

- `parse` reads a text into a `Document`: each value a `Node`, with its kind,
  its span in the bytes of its UTF-8, its path and the key it is the value of,
  and each key an object has twice, as the spans of the two. `parseUnique`
  reads the same and refuses a text with a key twice, `repeated`, at the
  later key of the first such pair, as the crate's `parse_unique` does.
  `parseObject` reads a stranger's bytes so in one call, as UTF-8 and as
  one object, `not_an_object` where the value is none, as the crate's
  `parse_object` does.
- `parseFrame` reads a text as one object with each key once, within its
  reader's own bytes and depth, and throws what the reader makes of why it
  is none, as the crate's `parse_frame` does. `asString` is what a node
  says where it is a string, the crate's `Node::as_str`.
- `itemised` reads a list of many people's things item by item, as the
  crate's `Itemised` does: `outer()` is the text with each item only named,
  and `item(node)` the one a value of it stands for, whose `read()` throws
  for that item alone.
- `Document.value` and `read` give what the text says: `null`, a bool, a
  string, a `JsonNumber` as it is written, a list, or a `JsonObject`. They
  refuse a text with a key written twice, `repeated`: some readers take the
  first and others the last, so it says two things.
- A `JsonError` names its reason, `kind`, by the word every language uses:
  `end`, `unexpected`, `number`, `escape`, `surrogate`, `control`,
  `trailing`, `too_large`, `too_deep` or `repeated`, and for an edit
  `no_path`, `mismatch`, `key_exists`, `duplicate_key`, `spelling` or
  `range`, with the byte and the line it is at. It never quotes the text.
- `Document.set`, `put`, `insert`, `insertAt`, `remove` and `rename` plan an
  edit by path as the Rust crate's do, as `Edits`: each the bytes of UTF-8 it
  replaces and what it puts there, every other byte kept. What is added is
  written in the document's own style, read from it: its indent, its line
  end, the space around its colons and commas, and the characters its
  strings escape. Where it shows none, the `Layout` given to `parse` says.
  An edit that would pass the limits is refused, so every edit gives a text
  that reads again. `Edits.apply` makes them, and their JSON shows their
  ranges and lengths, never what they put in.
- A `Session` makes several edits on one text, each planned on the text as
  the ones before it left it: a key set after it was added, a path made and
  then filled. `edits()` answers what they did as changes to the text it was
  given, as few and as small as they leave it, for an editor that keeps its
  own positions.
- `quoted` writes a string as JSON, as `JSON.stringify` and the Rust crate's
  canonical form write one: the quote, the backslash and the control
  characters escaped, the rest as it is. `number` writes a double as
  ECMAScript writes it, as the Rust crate's `number` does, and `undefined`
  for one that is no number or is infinite.
- `Document.canonical` writes the value as RFC 8785 writes it, as the Rust
  crate's `Document::canonical` does: keys sorted by their UTF-16 code
  units, numbers as ECMAScript writes them. A key twice is `repeated`, a
  number past the largest double `overflow`, and an integer no double holds
  `inexact`, unless `integers` is `rounded`.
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
- `rpcCall` and `rpcReply` write a JSON-RPC call and a server's reply, in 2.0
  or 1.0, as the Rust crate's `rpc` module writes them, and `rpcBatch`
  several as one batch; a failure's code is a whole number within
  ±(2⁵³ − 1), and `rpcReply` throws a `RangeError` for any other.
  `rpcRequests` and `rpcAnswers` read what a server
  received and what a client was answered from a `Document`, one envelope or
  a batch: a request with its method, its parameters as the document's own
  value and its id, an answer with its result or its fault, or an
  `RpcInvalid` that names its flaw as its `reason`, the byte it is at and
  the id a reply to it repeats.

`JSON.parse` keeps the last of two keys without a word, reads a number as a
double that loses what was written, and says where it stopped in words of its
own. Only JSON is read: no comments, no comma after the last member, no quotes
but `"`.

The answers are those of `vectors/json/parse/`, `edit/`, `session/`,
`canonical/`, `number/`, `quoted/`, `pointer/`, `compact/`, `indented/`,
`where/`, `duration/` and `rpc/`.

## What is the crate's alone

- `strict`, which reads JSON through serde into a caller's own types, each
  struct from an object. `parseUnique` refuses a key written twice here, and
  the types are the caller's to check.
- `quote_into`, which writes onto a text that is there. `quoted` answers one.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
