# @nightworksio/lunarlight-xml

HTML read as WHATWG's HTML Living Standard reads it, an event at a time
with the bytes of every part, and text and values written for HTML. It
reads and writes them as the Rust crate `lunarlight-xml` does with its
`html` feature, and the shared vectors in `vectors/xml/html` hold both
to that.

```ts
import { HtmlEscape, HtmlReader, unescape } from '@nightworksio/lunarlight-xml';

const bytes = new TextEncoder().encode('<p>Tom &amp; Jerry<p>next');
const reader = new HtmlReader(bytes, 512);
reader.next(); // { kind: 'start', tag: { name: 'p', start: 0, end: 3, … } }
reader.next(); // { kind: 'text', start: 3, end: 18, raw: false }
reader.next(); // { kind: 'end', start: 18, end: 18 }: the second `p` ends the first
unescape('Tom &amp; Jerry'); // 'Tom & Jerry'

new HtmlEscape().escape(`"it's" <b>`); // '&quot;it&#39;s&quot; &lt;b&gt;'
new HtmlEscape().text(`"it's" <b>`); // `"it's" &lt;b>`
```

- `HtmlReader` reads a page's UTF-8 within a depth of elements, and
  gives each start tag, each end, each text and each other part as the
  bytes it stands at. It gives the ends HTML implies: for void elements,
  for end tags left out, and for end tags that close more than one
  element. What only a tree could do, moving a part or making one up,
  is left to whoever builds one.
- What a tag ends is kept as elements open and close, not searched for,
  so a page costs time in its bytes, however deep it nests.
- An `XmlError` says why a page is read no further, by its `kind`:
  `syntax` where it ends inside a tag, which a browser drops, and
  `too_deep` where its elements nest past the depth. It holds nothing
  of the page.
- `unescape` reads what a text says between tags, each reference as a
  browser reads one there, and `isReferenceName` says whether a name is
  one HTML gives a character.
- `HtmlEscape` writes text and values for HTML: both quotes escaped and
  `'` as `&#39;`, or element text alone with only its `&` and `<`
  escaped, and keeps or drops a control character, which HTML takes in
  no spelling, as `Controls` says.

The crate reads XML too, and with `Options::flat` reads an element past
the depth beside the deepest; those are Rust's alone. Reading XML is
left to the readers TypeScript has of its own.

---

Part of [Lunarlight](https://github.com/nightworksio/lunarlight), the
NightWorksIO toolbox.
