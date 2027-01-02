# @nightworksio/lunarlight-schema

A JSON document checked against a JSON Schema (draft 2020-12), the schema read
into a model of types, and two such models compared for what a change breaks.

It answers as the Rust crate `lunarlight-schema` does, and the shared vectors
in `vectors/schema`, the official JSON Schema Test Suite's among them, hold
both to that, in Node and inside workerd. It needs
`@nightworksio/lunarlight-json`, `-http`, `-bytes` and `-secret`, and nothing
of Node's.

```ts
import { compare, Schema } from '@nightworksio/lunarlight-schema';

const schema = Schema.read(
    '{"type": "object", "properties": {"age": {"type": "integer", "minimum": 0}}, "required": ["age"]}',
);
schema.check('{"age": 42}'); // undefined
schema.check('{"age": -1}'); // a Failure: keyword 'minimum', at '/properties/age/minimum', span [8, 10]

Schema.read('{"minimun": 0}'); // throws a SchemaError: kind 'untaken', keyword 'minimun'

const panel = Schema.readAll('api.json', [
    ['api.json', '{"$ref": "defs/Panel.json"}'],
    ['defs/Panel.json', '{"type": "object", "properties": {"title": {"type": "string"}}}'],
]);
compare(panel.model(), panel.model()); // [], and each change with whom it breaks
```

- `Schema.readAll` reads the documents a caller hands over, each under a name:
  a path, resolved as RFC 3986 resolves a reference, or a URI. A `$ref`
  resolves among them, by a document's name, an `$id`, a JSON Pointer or an
  `$anchor`; a reference to anything else is refused as `remote`, and nothing
  is fetched.
- The keywords taken are `KEYWORDS`: every keyword of 2020-12 but
  `$dynamicRef`, `$dynamicAnchor`, `$vocabulary`, `unevaluatedItems` and
  `unevaluatedProperties`. A schema that uses any other, anywhere, is a
  `SchemaError` of the kind `untaken` that names the keyword and its place.
  `format` and the content keywords assert nothing, as 2020-12 reads them by
  default.
- The entry `@nightworksio/lunarlight-schema/formats` asserts `format` where a
  caller asks, as the crate's `Schema::asserting_formats` does:
  `assertingFormats(schema)` is the same schema with a string of one of the
  19 `FORMATS` that is not of it off by `format`, each read as its RFC writes
  it, host names in any script by IDNA2008. It is an entry of its own, as
  IDNA2008's tables weigh more than the rest of the package, and it needs
  `@nightworksio/lunarlight-calendar` and `-ip` besides. A moment is read by
  the calendar package's `isDateTime` and a reference by the http package's
  `isUri` and its kin, which a text is asked without a schema too.

```ts
import { Schema } from '@nightworksio/lunarlight-schema';
import { assertingFormats } from '@nightworksio/lunarlight-schema/formats';

const schema = assertingFormats(Schema.read('{"format": "date-time"}'));
schema.check('"yesterday"'); // a Failure: keyword 'format'
schema.assertsFormats(); // true
```

- A pattern is read as the part of ECMA-262's `u` mode every language reads
  alike, and searched for by the machine the crate carries, in time linear in
  the text, not by `RegExp`; lookaround, backreferences and Unicode properties
  are refused as `pattern`.
- `check` answers the first place a value is off, a `Failure` with the
  keyword, its document and place, and the bytes of the value, never the
  value. Numbers are decimals as they are written, so `0.3` is a multiple of
  `0.1` and `1e400` is greater than every double, and a length counts
  characters.
- `checkEvery` answers every place it is off, up to a count the caller
  gives: each an `Unmet`, the JSON Pointer of the place in the value and
  its first `Failure` there. A member that has to be there and is not is
  a place of its own.
- `Limits` bound each document's bytes and depth, the documents, the
  schemas, a pattern's instructions, how deep a check nests and the work it
  does.
- `model` reads the types: structs, tagged and untagged unions, aliases,
  lists, tuples, maps, closed sets and nullable types, with a field that may
  be left out told apart from one that may be null. `compare` lists what
  changed between two models, and whether each change breaks a client that
  reads values of a type, one that writes them, or both. The options of an
  untagged union are matched by the key each has of its own, where every one
  has, so that an option added is an addition.
- `readAll` takes a keyword of the caller's that marks a secret, such as
  `x-secret`, and the model has what is so marked as a `secret` type.
- A `Schema` shows how many documents and schemas it holds and nothing they
  say, and an error names places in a schema and bytes of a value.
