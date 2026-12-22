# Reading the web

What a crawler, a reader and a federated server read from strangers'
sites: each document read within bounds, with addresses resolved, and
nothing fetched that the caller did not send.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`feed`](#feed) | RSS, Atom and JSON Feed read into one model | yes | | |
| [`crawl`](#crawl) | `robots.txt` as RFC 9309 reads it, and sitemaps | yes | yes | yes |
| [`jsonld`](#jsonld) | the JSON-LD blocks of a page, as a browser finds them | yes | yes | yes |
| [`hls`](#hls) | HLS playlists read, with every address resolved | yes | | yes |
| [`activitypub`](#activitypub) | an inbox's checks, and deliveries and fetches as requests | yes | | yes |

## `feed`

<!-- from: crates/lunarlight-feed/src/lib.rs -->

```rust
use lunarlight_feed::{Format, Markup, Options, read};

let text = r#"<rss version="2.0"><channel><title>Notes</title>
  <item><guid>n-1</guid><title>Hello &amp; welcome</title><link>/hello</link>
    <description>&lt;p&gt;Hi&amp;nbsp;there&lt;/p&gt;</description>
    <pubDate>Sat, 31 Oct 2026 12:00:00 GMT</pubDate></item>
</channel></rss>"#;
let options = Options::new().address("https://notes.example/feed.xml");
let feed = read(text.as_bytes(), &options)?;
assert_eq!(feed.format(), Format::Rss);
let entry = &feed.entries()[0];
assert_eq!(entry.identity(), Some("n-1"));
assert_eq!(entry.title().map(|title| title.as_str()), Some("Hello & welcome"));
assert_eq!(entry.link(), Some("https://notes.example/hello"));
```

A body says its markup, so HTML is never taken for text. See the
[crate README](../../crates/lunarlight-feed/README.md) and
[the spec](../spec/l2-web.md).

## `crawl`

<!-- from: crates/lunarlight-crawl/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_crawl::{Entry, Grouping, Limits, Robots, Sitemap};

let text = "User-agent: *\nDisallow: /cart\nCrawl-delay: 2\n\nSitemap: https://shop.example/sitemap.xml\n";
let robots = Robots::answered(200, text, Limits::new());
let agent = robots.agent("ExampleBot/1.0", Grouping::Named);
assert!(agent.allows("/products/1"));
assert!(!agent.allows("/cart?add=1"));
assert_eq!(agent.crawl_delay(), Some(Duration::from_secs(2)));
assert_eq!(robots.sitemaps(), ["https://shop.example/sitemap.xml"]);
```

<!-- from: bindings/php/tests/CrawlClassesTest.php -->

```php
$robots = Robots::read(
    "User-agent: friendly\nAllow: /recipes/\n\nUser-agent: *\nDisallow: /\nCrawl-delay: 2.5\n"
        . "Sitemap: https://example.com/sitemap.xml\n",
);
self::assertSame(Availability::Read, $robots->availability);
self::assertSame(['https://example.com/sitemap.xml'], $robots->sitemaps);
```

`Robots::answered` takes the status the file came with, as RFC 9309
says: a `4xx` allows every path, and a `5xx`, a `429` or no answer
allows none. See the
[crate README](../../crates/lunarlight-crawl/README.md),
[the spec](../spec/l2-web.md) and [`vectors/crawl`](../../vectors/crawl).

## `jsonld`

The `<script type="application/ld+json">` blocks of a page, found where
a browser finds them; a broken block is skipped and said, and the rest
are kept:

<!-- from: bindings/php/tests/JsonLdClassesTest.php -->

```php
$page = Page::read($html);
self::assertNull($page->stop);
self::assertCount(2, $page->blocks);
```

It also writes a block that cannot close its element, and reads an ISO
8601 duration exactly. See the
[crate README](../../crates/lunarlight-jsonld/README.md),
[the spec](../spec/l2-web.md) and [`vectors/jsonld`](../../vectors/jsonld).

## `hls`

<!-- from: crates/lunarlight-hls/src/lib.rs -->

```rust
let options = Options::new().address("https://origin.example/show/main.m3u8");
let playlist = read(text.as_bytes(), &options)?;
assert_eq!(playlist.kind(), PlaylistKind::Multivariant);
let resolved: Vec<_> = playlist.addresses().iter().filter_map(|address| address.resolved()).collect();
assert_eq!(resolved, ["https://cdn.example/low.m3u8", "https://origin.example/show/audio/en.m3u8"]);
let reasons: Vec<_> = playlist.skipped().iter().map(|skipped| skipped.reason()).collect();
assert_eq!(reasons, [Skip::Comment, Skip::TagCase]);
```

Variables are substituted, and what is skipped says why. See the
[crate README](../../crates/lunarlight-hls/README.md),
[the spec](../spec/l2.md) and [`vectors/hls`](../../vectors/hls).

## `activitypub`

`ActivityPub` with no runtime: the documents a server is known by, what
an inbox checks of a delivery before anything reads it, and a delivery,
a fetch and a discovery as requests for any `Http`.

<!-- from: crates/lunarlight-activitypub/src/lib.rs -->

```rust
let headers = Headers::received([("Host", "social.example")]);
let delivery = Delivery { method: "POST", path: "/inbox", headers: &headers, body: b"{}" };
let clock = FakeClock::at(Timestamp::UNIX_EPOCH);
let refused = Inbox::new("social.example").check(delivery, &clock).unwrap_err();
assert_eq!(refused.kind(), "unsigned");
```

A signed delivery names its key; the signature is checked through
[`signature`](webhooks.md#signature) and `crypto`'s ports.

A `NodeInfo` document is written in the schema's order, or opted into
sorted order: every object's keys, the server's own metadata included.

<!-- from: crates/lunarlight-activitypub/src/nodeinfo.rs -->

```rust
let limits = New::Object(vec![("posts", New::Number("5")), ("bytes", New::Number("1.50"))]);
let written = info.to_json_sorted_with(&[("limits", limits)]).unwrap();
assert!(written.starts_with(
    r#"{"metadata":{"limits":{"bytes":1.5,"posts":5},"nodeName":"Relay"},"openRegistrations""#
));
```

Sorted is RFC 8785's form, so numbers are written as ECMAScript writes
them. See the
[crate README](../../crates/lunarlight-activitypub/README.md),
[the spec](../spec/l2-web.md) and [`vectors/activitypub`](../../vectors/activitypub).
