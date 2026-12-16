# lunarlight-jsonld

Layer 2, engines: the JSON-LD a web page holds, read within bounds as a
browser finds it, and written so that it cannot close its element.

A page says what it is about in `<script type="application/ld+json">`
blocks: a recipe, a product, an organisation, a podcast's episode, as
schema.org names them.

A reader of a stranger's page has to find those blocks where a browser
finds them, take the ones a careless writer broke without losing the
rest, and find each thing a block describes however the block is laid
out. A writer has to put data there that no value of it can end early.

- `read` finds every block through `xml`'s HTML reader, so a block
  ends where a browser ends it: at its first `</script`, but for one
  that closes a `<script` written after a `<!--` in it. A `</script`
  written inside one of its strings so breaks it, and it is skipped.
  A block's text has the references HTML writes read, as some writers
  escape it, and a carriage return, a line feed or a tab written as it
  is inside one of its strings is taken as its escape, as writers leave
  them there. The page is read within the `Limits` of its
  `Options`: one of more bytes than they read is not read at all, and
  where one is too deep, or ends inside a tag, the `Page` says where
  reading stopped and keeps every block before it.
- `Page::data` reads each block as JSON, through `json`, within the
  limits of the options, and lists the ones that are not JSON. Its
  `Data::nodes` are the things the blocks describe: every object
  reached from a block's own value through arrays and `@graph`, which
  are flattened, and through the values of other members, each of which
  is a step deeper, to the depth the options allow. What `@context`
  holds is no node.
- `Node::is` matches a node's `@type` whether it is a string or an
  array of them, and whether it names a type by its name alone or by its
  full IRI in one of the vocabularies the options name, schema.org's by
  default: `Recipe`, `["Thing", "Recipe"]` and
  `https://schema.org/Recipe` are each a recipe.
- `read_duration` reads an ISO 8601 duration, such as a recipe's
  `PT1H30M` or an episode's `PT1H2M3.5S`, as a length of time, and
  `write_duration` writes one so.
- `script` and `script_text` write a JSON text into a script
  element with every `<` escaped, so that nothing in the data can close
  the element or open a comment in it.

What a node of a given type holds, a recipe's ingredients or a product's
offers, is the caller's to read from its JSON: this reads JSON-LD as
data in a page, not as a graph a JSON-LD processor expands, and no
`@context` is fetched or applied.

With the `problem` feature, which is off by default, a
`DurationError` and a `Stop` explain themselves as a
`lunarlight_problem::Problem`.

Nothing here fails on a page: a block that is not JSON is skipped and
named, and a page cut short keeps what came before the cut. Time and
memory are linear in the page, times the depth of its HTML, and the
limits bound both.

The answers are in `vectors/jsonld/`, for every implementation that
reads them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
