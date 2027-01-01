# lunarlight-markdown

Layer 2, engines: Markdown and MDX documents, read with the bytes every
node is written in, and their front matter changed with every other byte
left as it was.

A tool that changes a document, to translate it or to fix a link,
replaces the bytes of one part and leaves the rest as its author wrote
it. So `parse` hands back the parser's tree with each node's place in
the text, and a `FrontMatter` knows where each of its fields is and
writes a new value in the field's own style.

- `parse` reads `CommonMark`, with GitHub's additions, as MDX, or
  both, as `Options` say.
- `FrontMatter::find` finds YAML or TOML front matter,
  `FrontMatter::fields` reads its text values, and
  `FrontMatter::set` changes one. YAML is read and set by
  `lunarlight-yaml`, and what it refuses, such as a tag, a merge key or
  a key written twice, is refused as `Kind::Yaml`.
- `links` finds every link and image of a document, where it is
  written and where it leads, and every link reference definition, for
  a tool that holds a translation to the links of its source.
- `chat` writes Markdown in the markup a chat target reads, as the
  caller's `chat::Profile` describes it, and cuts it into messages
  that each fit the target. A profile may cut a piece no message holds
  as a last resort, and the `_or_literal` forms never fail: Markdown
  they refuse is written as its text, saying why. With the `testing`
  feature, which is off by default, `chat::inert` judges whether a
  message is inert, for a caller's tests and fuzz targets.
- With the `html` feature, which is off by default, `html` reads HTML
  from anyone into Markdown or plain text, `html::text_flattened` reads
  all of a page into plain text however long and deep it is, what nests
  past a depth read beside the deepest, and, with `parse` too,
  `html::render` writes Markdown as HTML, safe to show by default, each
  link's target passed through a function of the caller's where it
  names one, as a site of documents links its pages.
- `escaped` writes a text as Markdown that shows it as it is, for a
  name or a title put into Markdown a caller writes, and `unescaped`
  reads its backslash escapes, for a piece of Markdown a caller took
  out of a document.

All but `html`'s readers, `escaped` and `unescaped` is the `parse`
feature's, which is on by default. A program that only reads HTML, in
every build it makes, wasm among them, takes `html` without the default
features, and with it neither the parser nor YAML nor TOML: the HTML
reader reads the lines it writes without the parser. `escaped` and
`unescaped` are in every build.

The tree is `markdown-rs`'s, re-exported as `mdast` and `unist`, so
a caller matches on it without a dependency of its own. `markdown-rs` is
the one parser in Rust that reads `CommonMark`, GFM and MDX with the
bytes of every node and builds for wasm.

It stops the process on some documents rather than refuse them, and on wasm
that cannot be caught: `parse` refuses each such document before the
parser sees it, and a fuzz target holds it to that.

Behind the guards, where a panic unwinds, as on a native target by default,
a panic on a shape no guard knows is caught and the text refused as
`syntax`; on wasm and with `panic = "abort"` the guards stand alone. The
panic hook still runs, and the default one prints the parser's message,
which may quote the text.

Its time grows faster than the text for some shapes, so `Limits` bound the
size and the depth of what is read.

An `Error` says what is wrong and where, and never quotes the
document. With the `problem` feature, which is off by default, it
explains itself as a `lunarlight_problem::Problem`.

```rust
use lunarlight_markdown::{Options, parse};

let text = "---\ntitle: Hello\n---\n# Hello *world*\n";
let options = Options::new().gfm().front_matter();
let document = parse(text, &options)?;
let heading = document.tree().children().and_then(|blocks| blocks.first());
let at = heading.and_then(|heading| heading.position()).map(|at| at.start.offset);
assert_eq!(at, Some(21));

let front = document.front_matter().expect("it has front matter");
let fields = front.fields(text, &options)?;
assert_eq!(fields[0].value(), "Hello");
let changed = front.set(text, &["title"], "Hallo: wereld", &options)?;
assert_eq!(changed, "---\ntitle: 'Hallo: wereld'\n---\n# Hello *world*\n");
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
