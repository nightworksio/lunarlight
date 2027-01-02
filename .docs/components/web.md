---
goal: Read the web
---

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
| [`activitypub`](#activitypub) | an inbox's checks, and deliveries and fetches as requests | yes | yes | yes |
| [`browser`](#browser) | a browser driven over its WebSocket, and screenshots of marked elements | yes | | yes |
| [`open`](#open) | a page of this machine, opened in the person's browser | yes | | |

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

<!-- from: crates/lunarlight-jsonld/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_json::{Limits, Step};
use lunarlight_jsonld::{Options, read, read_duration, script};

// A page fetched from a stranger's site, with one block it broke.
let html = r#"<html><head>
<script type="application/ld+json">{"@type": "Recipe", "name": "Pancakes", "totalTime": "PT25M"}</script>
<script type="application/ld+json">{"@type": "Organization",</script>
</head></html>"#;

let page = read(html, &Options::new());
let data = page.data();
// The broken block is skipped and named, and the recipe is still read.
assert_eq!(data.skipped().count(), 1);
for recipe in data.nodes().into_iter().filter(|node| node.is("Recipe")) {
    let field = |name| recipe.json().get(Step::Key(name)).and_then(|value| value.as_str());
    assert_eq!(field("name"), Some("Pancakes"));
    let time = field("totalTime").map(read_duration).transpose()?;
    assert_eq!(time, Some(Duration::from_secs(25 * 60)));
}

// A product of the shop's own, written so that no value can end the element.
let block = script(r#"{"@type":"Product","name":"</script><b>"}"#, Limits::new())?;
assert!(!block.contains("</script><b>"));
```

<!-- from: packages/ts/jsonld/README.md -->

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
let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
let refused = Inbox::new("social.example").check(delivery, &clock).unwrap_err();
assert_eq!(refused.kind(), "unsigned");
```

A signed delivery names its key; the signature is checked through
[`signature`](webhooks.md#signature) and `crypto`'s ports.

A `NodeInfo` document is written in the schema's order, or opted into
sorted order: every object's keys, the server's own metadata included.

<!-- from: crates/lunarlight-activitypub/src/nodeinfo.rs -->

```rust
let limits = New::Object(vec![("posts", New::from(5_u8)), ("bytes", New::number("1.50")?)]);
let written = info.to_json_sorted_with(&[("limits", limits)]).unwrap();
assert!(written.starts_with(
    r#"{"metadata":{"limits":{"bytes":1.5,"posts":5},"nodeName":"Relay"},"openRegistrations""#
));
```

Sorted is RFC 8785's form, so numbers are written as ECMAScript writes
them.

In PHP the extension carries it under `Lunarlight\ActivityPub\`. A
delivery is `http`'s `Request`, for your own client to send, and an inbox
checks one before it fetches the sender's key:

<!-- from: bindings/php/tests/ActivityPubClassesTest.php -->

```php
$request = Outbox::delivery(Federated::INBOX, Federated::FOLLOW, new Ids(), 'app/1.0');
$request = Outbox::sign($request, Federated::KEY_ID, Federated::key());
$headers = Federated::received($request);
$signed = (new Inbox('inbox.example'))->check('POST', '/inbox', $headers, $request->payload()->expose());
$owner = Key::read(Federated::actor(), $signed->keyId);
self::assertInstanceOf(Owned::class, $owner);
$verified = $signed->verify($owner);
```

`Outbox::signMessage()` signs by RFC 9421, which an inbox here reads first.

See the
[crate README](../../crates/lunarlight-activitypub/README.md),
[the spec](../spec/l2-web.md), the
[TypeScript package](../../packages/ts/activitypub/README.md) and
[`vectors/activitypub`](../../vectors/activitypub).

## `browser`

A browser driven over the Chrome DevTools Protocol (Chrome, Chromium,
Edge) or WebDriver BiDi (Firefox), with no runtime; and on top a run
that shoots each page whole and each element marked with an attribute
such as `data-shot`, cut out by the browser.

<!-- from: crates/lunarlight-browser/src/lib.rs -->

```rust
let plan = Plan::new(["https://app.example/pricing?token=t-1"])?;
let mut shots = Shots::new(plan, Protocol::Cdp);
let effects = shots.start(Timestamp::UNIX_EPOCH);
let [Effect::Send(open), Effect::Wait(until)] = effects.as_slice() else { unreachable!() };
assert_eq!(
    open.as_str(),
    r#"{"id":1,"method":"Target.createTarget","params":{"url":"about:blank"}}"#
);
// The page has thirty seconds.
assert_eq!(until.as_second(), 30);
assert!(!format!("{shots:?}").contains("t-1"));
```

The caller carries the frames, or `Driven` does over any `WebSockets`.
`Plan::texts` shoots each text an application marked with its translation
key by [`textmark`](text.md#textmark) as well, with a box drawn around it.
`Plan::prepared_by` signs in first, each value a `Secret`.

A page that never loads, crashes or answers out of bounds fails with a
reason, and the run goes on in a new tab.

The browser loads each address it is given from where it runs, so a
plan made from a stranger's addresses needs the browser itself kept
from what it must not reach. Safari is not driven: it has no WebSocket
of its own to drive it over. See the
[crate README](../../crates/lunarlight-browser/README.md) and
[the spec](../spec/l2-web.md).

`lunarlight-shots` is the run as a command. It starts a Chrome, a
Chromium, an Edge or a Firefox that is installed, headless and on a
profile of its own, or takes a running one's `--endpoint`, and writes
each PNG and a `manifest.json` into a directory.

```text
lunarlight-shots --out shots --browser firefox https://app.example/pricing
```

It connects to the browser on this machine and to nothing else, and
downloads no browser. Its library has a `Tab`, by which a test tries a page
with a keyboard's own keys and reads what a screen reader is handed. See its
[crate README](../../crates/lunarlight-shots/README.md).

## `open`

A command that serves a page on this machine opens it for whoever ran it:

<!-- from: crates/lunarlight-open/src/lib.rs -->

```rust
use lunarlight_open::{Page, open};

let page = Page::new("http://127.0.0.1:8080/?code=1&state=2")?;
if let Err(none) = open(&page) {
    println!("{none}. Open this page yourself: {}", page.address());
}
```

A `Page` is at `localhost` or a loopback address, and any other is
refused. It is handed to the platform's opener as one argument, which no
shell reads. `open` waits five seconds at most, and answers an `OpenError`
over SSH, with no display, with no opener or where the opener failed.

It holds the thread it is called on. A server on one thread calls it from
another, as `tokio`'s `spawn_blocking` does. See the
[crate README](../../crates/lunarlight-open/README.md) and
[the spec](../spec/l3.md).
