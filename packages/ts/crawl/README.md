# @nightworksio/lunarlight-crawl

A site's robots.txt and its sitemaps, read as a polite crawler reads
them, within bounds, and sitemaps written. It reads and writes them as
the Rust crate `lunarlight-crawl` does, and the shared vectors in
`vectors/crawl` hold both to that.

```ts
import { Entry, Robots, Sitemap } from '@nightworksio/lunarlight-crawl';

const robots = Robots.answered(200, 'User-agent: *\nDisallow: /cart\nCrawl-delay: 2\n');
const agent = robots.agent('ExampleBot/1.0');
agent.allows('/products/1'); // true
agent.check('/cart?add=1'); // { allowed: false, by: 'matched', rule: Rule { line: 2, … } }
agent.crawlDelay; // 2000, in milliseconds
Robots.answered(503, '').allows('ExampleBot', '/'); // false: the site cannot say

const text = Sitemap.urls([new Entry('https://shop.example/a?x=1&y=2')]).write();
Sitemap.read(new TextEncoder().encode(text)).entries[0]?.loc; // 'https://shop.example/a?x=1&y=2'
```

Nothing is fetched: the caller fetches each file and hands over what it
answered.

- `Robots.answered` reads the answer to `/robots.txt` by its status, as
  RFC 9309 says: a success is read, a 3xx left unfollowed and a 4xx other
  than 429 are `unavailable`, so every path is allowed, and a 429, a 5xx
  or any other status `unreachable`, so none is. `Robots.read` reads a
  text, and `Robots.unreachable` stands for no answer at all.
- `Robots.agent` gathers the groups that apply to a crawler by the
  product token its user agent starts with: those that name it, merged,
  or those of `*` where none does, as RFC 9309 has it; with the `merged`
  grouping, the named groups and those of `*` together. Its `crawlDelay`
  is the largest of their `Crawl-delay`s, in milliseconds.
- `Agent.check` says what the rules say of a path, and why: the rule with
  the most bytes decides once a path and a rule are percent-encoded
  alike, an `Allow` wins a tie, `*` is any run of bytes and a final `$`
  the end of the path. `/robots.txt` is always allowed.
- A robots.txt is a stranger's text, read within `Limits`: its bytes, cut
  at its last whole line (`cut`), its rules, a rule's bytes and wildcards
  (one past a cap is not read, and `skipped` counts it), a path's bytes and
  the steps of one question. Each rule is matched with one place to go back
  to, so it costs at most its length times the path's; a path past its cap
  or a question past its steps is disallowed. A step is counted as the
  Rust crate counts it, so a question is spent at the same step in either.
- `Sitemap.read` reads a sitemap or a sitemap index from its bytes, an
  element at a time with no document type and no entity it declares, and
  `Sitemap.write` writes one with each address once, a page's images under
  the image extension, and every text escaped so it closes nothing. A
  `SitemapError` names its `kind` and its line, and a `WriteError` its
  `kind` and the entry at fault; neither holds a part of the sitemap.
- `Sitemap.within` says whether an entry's address is within the site of
  the sitemap, read from a URL, as the sitemap protocol holds it. Reading
  keeps every entry, since a site's robots.txt may name another's sitemap,
  so whoever fetches what it lists asks this first and decides.
