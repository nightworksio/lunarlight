# @nightworksio/lunarlight-jsonld

The JSON-LD a web page holds, found as a browser finds it and walked
within bounds, and JSON-LD written so that no value can close its
element. It reads and writes them as the Rust crate `lunarlight-jsonld`
does, and the shared vectors in `vectors/jsonld` hold both to that.

```ts
import { Limits, Options, read, readDuration, script } from '@nightworksio/lunarlight-jsonld';

const page = read(html);
for (const node of page.data().nodes()) {
    if (node.is('Recipe')) {
        // node.json is the recipe's object, as `json` reads it.
    }
}
readDuration('PT1H30M'); // 5400000000000n, in nanoseconds
script('{"@type":"Review","reviewBody":"</script>"}');
// '<script type="application/ld+json">{"@type":"Review","reviewBody":"\u003c/script>"}</script>'
read(html, new Options().limits(new Limits().depth(2).htmlDepth(64)));
```

A page says what it is about in `<script type="application/ld+json">`
blocks, as schema.org names it: a recipe, a product, an organisation.
A reader of a stranger's page has to find those blocks where a browser
finds them, take the ones a careless writer broke without losing the
rest, and find each thing a block describes however the block is laid
out.

- `read` finds every block through an HTML reader that reads a page as
  the Rust crate's `xml` reads it. A block ends where a browser ends it,
  at its first `</script`, so one with `</script` inside a string is
  broken there and skipped. A script in a comment, a `textarea` or any
  other element whose text is raw is no block. A block's text is read
  as a browser reads it, and has its references read only where it is
  not JSON as written, so a `&quot;` in a string stays in it. A carriage
  return, a line feed or a tab written as it is inside a string is taken
  as its escape. The options'
  `Limits` bound the page: one of more than 10 MiB of UTF-8 by default
  is not read and stops as `too_large`, and one nested deeper than 512
  elements by default, or one that ends inside a tag, stops there, and
  its `stop` says where; every block before it is kept.
- `Page.data` reads each block as JSON within the limits' `json`.
  `skipped` names each block that is not JSON, and `nodes` lists every
  object reached from a block's value: through arrays and `@graph` at
  the same depth, and through other members a step deeper, to 6 steps
  by default. `@context` holds no node.
- `Node.is` and `Node.types` read `@type` as a string or an array of
  them, and a type named by its full IRI in one of the options'
  vocabularies, schema.org's by default, as its name.
- `readDuration` reads an ISO 8601 duration exactly, as a `bigint` of
  nanoseconds: days, weeks, hours, minutes and seconds, and a fraction
  of the last part. Years and months, which have no one length, are
  refused as `calendar`. `writeDuration` writes hours, minutes and
  seconds. A `DurationError` says why by its `kind`.
- `script` and `scriptText` write JSON into a script element with every
  `<` written as `\u003c` and every `&` as `\u0026`, which JSON reads
  back as themselves, so that no value can end the element, open a
  comment in it or read as a reference. A text that is not JSON
  is refused with a `JsonError`.

What a node of a given type holds is the caller's to read: this reads
JSON-LD as data in a page, not as a graph a JSON-LD processor expands,
and no `@context` is fetched. Nothing a block says is shown when a page,
its data or a node is logged.

---

Part of [Lunarlight](https://github.com/nightworksio/lunarlight), the
NightWorksIO toolbox.
