# Lunarlight — specification, L2 engines that read the web

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines that
read what a site publishes for others to read: its feeds, its robots.txt
and sitemaps, the data its pages hold, and what a server of the fediverse
is found and known by.

The others are in [L2 engines](l2.md),
[L2 engines that speak to services](l2-services.md),
[L2 engines that speak to chats](l2-chat.md) and
[L2 engines that read what people write](l2-text.md).

## L2 `lunarlight-feed` (Rust only)

- RSS 2.0, RSS 1.0, Atom and JSON Feed read into one model, over `xml` and
  `json`: a `Feed` with a title, a link and its `Entry`s, each with an
  identifier, a link, a title, a summary or its full text, and when it was
  published or changed, and, where the feed is paged as RFC 5005 pages
  one, the address of its next page (`Feed::next`): Atom's link that is
  `next`, in an RSS feed too, and JSON Feed's `next_url`. `read` tells
  which format a text is in.
- A text is given as the feed declares it, plain, HTML or XHTML. Turning
  HTML into anything else is the caller's.
- A relative link is read against its `xml:base` and the address the feed
  was fetched from, and only a link that is then a web address is given.
  The address is held as a `SecretText`, and its user, password, query and
  fragment are never carried into a link. `Entry::written_link` is the
  link as the feed writes it, trimmed, read against no base and held to
  no scheme, for a reader that knew an entry by it; `link` is what to
  show and open.
- Every field may be missing, and a date that cannot be read is. An
  entry's identity and time fall back from one field to the next, as
  readers do.
- A feed a reader follows is polled by `Poll`, an `http::Flow` that sends
  nothing itself and reads the feed back through `http`'s `ReadBack`, as
  every listing a service polls is read: its address asked only for what
  changed since the `Cursor`'s validators (a `304` finds nothing and
  keeps the cursor), then each next page, followed at the address's
  origin alone, while the last held no entry read before, up to the most
  pages the caller reads. It finds http's `Polled`: the entries the poll
  before had not read, each once, the next cursor, which remembers twice
  the ids the read listed and never fewer than the cursor before held, up
  to twice the most entries a page may hold, and whether the read was cut,
  at the most pages or at a next page elsewhere; beside it, as a `Found`,
  the feed's `Head` (its format, title and link) as its first page says
  them, none where that answered `304`, and the first page's `Date`, so a
  reader names its events by the feed's title and dates a first poll by
  the server's clock. An entry is told by its identifier, or else its
  link as written, never by its times, which its author writes; one with
  neither is found at every poll. A page refused, too long or no feed is
  a `PollError`, which explains itself behind `problem`, and the cursor
  is the caller's as it was. `vectors/feed/poll/`.
- Nothing is fetched but by a poll. A feed is read within 4 MiB, 128 levels and 10,000
  entries by default, and a feed with more entries is refused, not cut
  short. No entity a document declares is expanded; HTML's named
  references, which feeds write as if XML had them, read as HTML reads
  them.
- An error is a kind, a byte offset and a line, never a part of the feed.

## L2 `lunarlight-crawl` (Rust + TS, ext)

- A site's robots.txt read as RFC 9309 reads it. `Robots::answered`
  reads the answer by its status: a success is read, a 3xx left
  unfollowed and a 4xx other than 429 mean no file, so every path is
  allowed, and a 429, a 5xx or no answer mean the site cannot say, so
  none is. A line ends at `\r\n`, `\n` or a lone `\r`, a `#` starts a
  comment, and a record is a key, a `:` and a value, the key in any case;
  a run of `User-agent` lines opens a group, which a rule or a
  `Crawl-delay` closes. `Sitemap` lines are kept in order, and any other
  record is passed over.
- `Robots::agent` gathers the groups a crawler's product token names,
  merged into one, or those of `*` where none does (`Grouping::Named`, the
  default); `Grouping::Merged` takes the named groups and those of `*`
  together. A token is the run of letters, `_` and `-` a `User-agent`
  value starts with, in lower case, and matches whole. Its crawl delay is
  the largest of those groups', to the millisecond, at most a billion
  seconds.
- A path and a rule are compared percent-encoded alike: each byte past
  ASCII encoded, an unreserved character decoded and every other encoding
  in capitals, `*` and `$` in a path written `%2A` and `%24`. In a rule
  `*` is any run of bytes and a final `$` the end of the path. The rule
  with the most bytes decides, `Allow` wins a tie, and no rule allows;
  `/robots.txt` is always allowed.
- The file is a stranger's, read within `Limits`: 500 KiB (cut at its last
  whole line, and said so), 10,000 rules of at most 2048 bytes and 16
  wildcards (one past a cap is skipped and counted), a path of at most
  4096 bytes and a million steps for each question. A rule is matched
  with one place to go back to, so it costs at most its length times the
  path's; a path past its cap or a question past its steps is disallowed,
  and the step a question takes is counted the same in every language.
- `Sitemap::read` reads a sitemap or a sitemap index through `xml`, an
  entry at a time, within 50 MiB, 50,000 entries and a depth of 16: each
  entry's `loc`, `lastmod`, and for a page `changefreq`, `priority` and
  its images' `loc`, an element known by its local name whatever its
  prefix, and an entry with no `loc` skipped and counted. A document type,
  an entity XML does not define and a root that is neither are refused.
  `Sitemap::write` writes each address once, an image extension only
  where a page has an image (at most 1000 each), every text escaped so it
  closes nothing, and refuses a character XML cannot hold, more entries
  than 50,000 and more bytes than 50 MiB. An `Error` names the line and
  never the text, and behind the `problem` feature it and a `WriteError`
  explain themselves as a `Problem`. Vectors under `vectors/crawl/`, RFC
  9309's examples among them.
- The TS package reads and writes the same files with its own code and
  answers the same vectors, a question spent at the step the crate spends
  it; a crawl delay is a number of milliseconds. The extension's
  `Lunarlight\Crawl\…` answers them over the crate, a robots.txt taken as
  the bytes it was fetched as, and a path and an agent as bytes too, each
  piece that is not UTF-8 read as U+FFFD; its `SitemapError` and
  `WriteError` implement `Problem\Explain` where the build carries
  `problem`.

## L2 `lunarlight-jsonld` (Rust + TS, ext)

- The JSON-LD a web page holds, found as a browser finds it. `read` walks
  the page through `xml`'s HTML reader and takes each `<script>` whose
  `type` is `application/ld+json`, in any case and with space around it.
  A script whose `type` has a parameter, one in a comment and one in an
  element whose text is raw (`title`, `textarea`, `style`, `noscript` and
  the like) is no block. A block ends where a browser ends it, at its
  first `</script` but for one that closes a `<script` written after a
  `<!--` in it, so a `</script` in one of its strings breaks it, and it is
  skipped; a block the page ends in runs to its end. Its text has HTML's
  references read, as between tags, and a raw carriage return, line feed
  or tab inside one of its strings taken as its escape, as careless
  writers leave them there. What a caller bounds is a `Limits`: the
  page's bytes (10 MiB by default), the depth of its elements (512), the
  depth of the walk (6) and `json`'s limits for each block. A page past
  its bytes is not read, since reading costs its bytes times the depth of
  its elements: it has no blocks and stops at the byte past the bound
  (`too_large`). Where a page is too deep or ends inside a tag, reading
  stops, the page says where (`too_deep`, `syntax`) and every block
  before is kept. A stop is a refusal of the kit's one shape, with its
  kind, its byte and its line, and words of its own.
- `Page::data` reads each block with `json`'s reader within the caller's
  limits and names each one that is not JSON with `json`'s refusal; the
  rest are read. Its nodes are every object reached from a block's own
  value, in the order written: through arrays and `@graph`, which are
  flattened, and through any other member's value, a step deeper each, to
  the depth of the walk. What `@context` holds is no node, and a member
  a later one of its key hides is passed over.
- A node's types are its `@type`, a string or the strings of an array,
  each full IRI in one of the caller's vocabularies (schema.org's, `https`
  and `http`, by default) read as the name after it; `Node::is` matches a
  name, or a full IRI in one of them, to any of them in its case.
  What a recipe or a product holds is the caller's to read from the
  node's JSON: no `@context` is fetched or applied.
- `read_duration` reads ISO 8601's `PnWnDTnHnMnS`, each part in order and
  any left out, in either case, the last with a fraction after `.` or
  `,`, a week 7 days and a day 24 hours; a year or a month that is not
  zero has no one length and is refused (`calendar`), a duration past
  2^63 − 1 seconds is refused (`too_long`), and any other text is refused
  (`syntax`). A part of a nanosecond is a whole one. `write_duration`
  writes hours, minutes and seconds, the parts that are zero left out,
  and `PT0S` for none.
- `script_text` and `script` write a JSON text, held to `json`'s limits
  and read first, into a script element with every `<` written as
  `\u003c`, so nothing in the data closes the element or opens a comment
  in it, and a byte order mark left out. With the `problem` feature a
  duration's refusal and a page's stop explain themselves. Vectors under
  `vectors/jsonld/`.
- The TS package reads pages through its own HTML reader, which follows
  `xml`'s line by line, and answers the same vectors: a block's span is
  in bytes of the page's UTF-8, a node's JSON is `json`'s, and a
  duration is a `bigint` of nanoseconds. The extension's
  `Lunarlight\JsonLd\…` answers them over the crate, a page taken as the
  bytes it was fetched as and held to the limits' bytes in those, each
  piece that is not UTF-8 read as U+FFFD and
  a block's place and a stop's told in those bytes, a node's JSON, path
  and types told by methods so that a dump of one shows where it is and
  not what it says; its `DurationError` and `Stop` implement
  `Problem\Explain` where the build carries `problem`.

## L2 `lunarlight-activitypub` (Rust + TS)

- ActivityPub without a runtime: the documents a server is found and known
  by, read within bounds; what an inbox checks of a delivery before
  anything reads it; and a delivery, a fetch and a discovery as requests,
  each sent by whatever client the caller holds. A request reaches a host
  a stranger named, so it is sent through a client that reaches only
  public addresses, such as `egress`'s.
- A document is read as plain JSON, by the names Activity Streams gives its
  members, once it names the Activity Streams context: no JSON-LD
  processor runs and no context is fetched. It is read whole within
  `Limits` before any of it is used, and an object with a key twice is
  refused. A count is held to 2^53 − 1, which every language reads alike.
  The `Content-Type` a server answers with is read strictly by default,
  and leniently where the caller's `Rules` choose that reading for servers
  that write it otherwise.
- `Ids` say what an id may be and the origin it is on, and an id is
  compared as the URL parser writes it. An `Actor`'s inbox and shared
  inbox are on its own origin, and `key` says what the document a key id
  names says of that key: `Owned` by an actor, or `Claimed` by one whose
  own document must list it. An id's host is held to `http`'s
  `HostName`, as a WebFinger account's is: `_`, a label over 63 bytes, a
  hyphen at a label's edge and the root's dot are refused.
- `Inbox` checks a `Delivery` in two steps, so that one that fails what can
  be seen of it costs no fetch: the signature covers the target, `Host`,
  `Date` and `Digest` or `Content-Digest` (RFC 9530); it was made within
  the window of the clock; the `Host` is the inbox's own; every digest is
  the body's; then the key is held by the actor whose document lists it,
  the signature is the key's, and the activity names that actor as its
  own. The signature is read and checked by `signature`'s `cavage`,
  through `crypto`'s `Verifier`, which is why the crate stands a rank
  above the engines that use none.
- `outbox` writes a delivery as a request signed through a `Signer`, and
  reads the inbox's answer as an `Outcome`. `webfinger` (RFC 7033) and
  `nodeinfo` ask, read and write their documents, each written with its
  members in one fixed order. A `NodeInfo` document is written with the
  server's own metadata after its `nodeName`, in the order given, a name
  written twice kept the first time. Asked for sorted, it is written as
  RFC 8785 writes it, every object's members, the metadata's included,
  sorted by key, and metadata with no such form is refused. `media`
  names the media types.
- A key, a signature and a header are never shown by an error, which says
  what went wrong by its `Kind`, with a server's status where that is the
  reason; behind the `problem` feature it explains itself as a `Problem`.
- The TypeScript package is pure, and reads JSON, URLs and keys with the
  `json`, `http` and `crypto` packages. Vectors under
  `vectors/activitypub/`.
