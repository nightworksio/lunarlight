# Lunarlight — specification, L2 engines that read the web

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the engines that
read what a site publishes for others to read: its feeds, its robots.txt
and sitemaps, and the data its pages hold; the one that has a browser
show a page; and what a server of the fediverse is found and known by.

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
- The bytes are read as XML tells its encoding, through `xml::decoding`:
  UTF-8, or UTF-16. Bytes that are not UTF-8 and declare ISO-8859-1,
  windows-1252 or US-ASCII are read as Windows-1252, as WHATWG reads all
  three. JSON is read only as UTF-8. An error's place counts in the bytes.
- White space before the XML declaration and a comment that holds `--` are
  no XML, and real feeds have them, so both are passed over. Every other
  text that is not well formed is refused.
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
  keeps the cursor, and is refused where the cursor holds none), then each
  next page, followed at the address's origin alone, while the last held no
  entry read before, up to the most pages the caller reads. It finds http's `Polled`: the entries the poll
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
  short. An entry that nests deeper is passed over and counted
  (`Feed::unreadable`, `Found::unreadable`), and costs no other; what does
  around the entries refuses the feed. No entity a document declares is expanded; HTML's named
  references, which feeds write as if XML had them, read as HTML reads
  them.
- An error is a kind, a byte offset and a line, never a part of the feed.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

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
  White space before the XML declaration and `--` in a comment are read
  past, as in a feed.
- `Sitemap::write` writes each address once, an image extension only
  where a page has an image (at most 1000 each), every text escaped so it
  closes nothing, and refuses a character XML cannot hold, more entries
  than 50,000 and more bytes than 50 MiB. An `Error` names the line and
  never the text, and behind the `problem` feature it and a `WriteError`
  explain themselves as a `Problem`. Vectors under `vectors/crawl/`, RFC
  9309's examples among them.
- `Sitemap::within` says whether an entry's address is within the site
  of the sitemap, read from a URL through `url`: the same scheme, host
  and port, and for a page a path under the sitemap's directory, as the
  sitemap protocol holds it; an index lists sitemaps anywhere on its
  site. Reading keeps every entry and only tells, since a site's
  robots.txt may name another's sitemap: the caller decides what it
  fetches.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.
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
  skipped; a block the page ends in runs to its end. Its text is read as
  a browser reads it, and has HTML's references read, as between tags,
  only where it is not JSON as written, so a `&quot;` in a string stays
  in it. A raw carriage return, line feed or tab inside one of its
  strings is taken as its escape, as careless writers leave them there. What a caller bounds is a `Limits`: the
  page's bytes (10 MiB by default), the depth of its elements (512), the
  depth of the walk (6) and `json`'s limits for each block. A page past
  its bytes is not read, since reading costs time in its bytes: it has no
  blocks and stops at the byte past the bound
  (`too_large`). Where a page is too deep or ends inside a tag, reading
  stops, the page says where (`too_deep`, `syntax`) and every block
  before is kept. A stop is a refusal of the kit's one shape, with its
  kind, its byte, its line and the limit it passed, and words of its own.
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
  `\u003c` and every `&` as `\u0026`, so nothing in the data closes the
  element, opens a comment in it or reads as a reference, and a byte
  order mark left out. With the `problem` feature a
  duration's refusal and a page's stop explain themselves. Vectors under
  `vectors/jsonld/`.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.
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

## L2 `lunarlight-browser` (Rust + TS)

- A browser driven over its WebSocket, with no I/O and no runtime, in
  the two protocols browsers speak there: the Chrome DevTools Protocol
  (`cdp`: Chrome, Chromium, Brave, Edge) and WebDriver BiDi (`bidi`: Firefox,
  and a driver of any browser). `cdp::command` writes a command with
  its id and, for a tab, its `sessionId`; `bidi::command` writes one
  with its id. `read` reads a frame as one JSON object within `Limits`
  (64 MiB, 64 deep), no member named twice, and `cdp::message` and
  `bidi::message` say what it is: a `Message::Reply`, a `Failure` or an
  `Event`.
- `Shots` runs a `Plan` and is written once, over a seam of five things
  asked of a browser: a tab of its own with a viewport and a device
  scale, a page loaded as far as the plan's `Wait` says, a function of
  the crate's called, the closed shadow roots counted, and a rectangle of
  the document captured as a PNG.
  Over the DevTools Protocol those are `Target.createTarget`,
  `Target.attachToTarget` (flat), `Page.enable`,
  `Page.setLifecycleEventsEnabled`, `Emulation.setDeviceMetricsOverride`,
  `Page.navigate` and its `Page.lifecycleEvent`,
  `Page.createIsolatedWorld`, `Runtime.callFunctionOn`,
  `DOMSnapshot.captureSnapshot`, `Page.captureScreenshot` with a `clip` beyond the viewport, and
  `Target.closeTarget`. Over BiDi they are `session.new`,
  `session.subscribe`, `browsingContext.create`,
  `browsingContext.setViewport`, `browsingContext.navigate` with its
  `wait`, `script.callFunction` in a sandbox, whose elements are written
  with the mode of their shadow roots,
  `browsingContext.captureScreenshot` with `origin: document` and a
  `clip`, and `browsingContext.close`.
- A run is told the time with each call (`start`, `received`, `tick`,
  `closed`) and answers with `Effect`s in their order: `Send`, `Page`,
  `Failed`, `Done` and, last while it goes on, `Wait`, the instant
  `deadline` names. The effects and the results are the same whichever
  protocol is spoken. Each page has a tab of its own, and a time
  (`WITHIN`, 30 seconds, or the plan's) from its tab being asked for to
  its last capture. Each command takes the next id, so a reply to a
  command given up on is the reply to nothing.
- Boxes are measured by one function, the constant `SCRIPT`, called in a
  world of its own with the marker and the most elements as arguments;
  nothing of a plan is written into its text. It measures every element
  at one moment of the layout and serves both protocols, which the
  DevTools Protocol's box model does neither of. It answers the page's
  size and, for each marked element, its name and its box in whole CSS
  pixels of the document.
- `Plan::texts(margin)` finds the texts marked by `textmark`, 256 of a page
  at most or `most_texts`. `FIND` reads text nodes and the attributes
  `placeholder`, `title`, `aria-label`, `alt` and a button's `value`, in the
  page, its open shadow roots and its frames of the same origin, and answers
  each marker as it stands with its place, box, whether any of it is seen
  and whether its end is there. The crate reads the marker, and a `Text` is
  its name, `Place`, rectangle, the rectangle of its shot (the margin around
  it, cut to the page) and its PNG or why it has none, `hidden` included.
  `HIGHLIGHT` draws its box as a popover, above any dialog, before it is
  captured. `PassedOver` counts the frames of another origin, the closed
  shadow roots (none where the browser does not say) and the markers that
  name nothing.
- `Plan::prepared_by` has 64 `Step`s at most carried out before the pages in
  a tab of their own: `go`, `fill`, `click`, `wait_for` and `wait_at`, which
  compares an address without its query. `ACT` does each, with the selector
  and the value as arguments, and answers `done`, `absent`,
  `elsewhere` or `unfit`; an absent element, or a call refused while the tab is between two documents,
  is asked for again every `POLL`, 100 milliseconds. The first step goes
  somewhere and the last waits or goes. A value is a `Secret`, and one bound
  to hosts is refused with the plan (`misdirected`) where the tab was last
  sent to another. `fill` is handed the origin the steps last went to or
  waited at and compares the page's own in the same call, so a page that led
  elsewhere is told no value and the step fails as `elsewhere`; a sign-in on
  another host is waited for by `wait_at` first. A step that fails is `Effect::Unprepared`, and every page
  fails as `not_prepared`.
- `cdp` tries a page as a person does too. `press` is the two commands of a
  key named with its modifiers, `Shift+Tab` or `j`, by which a browser moves
  the focus and presses a button, as it does for no event a script makes.
  `compose` and `insert` are an input method's, a text held and a text
  settled. `exposed` reads `Accessibility.getFullAXTree`: the role, name,
  description, value and states of each element, as a screen reader is
  handed them, without those it is not. `BiDi` has no such tree.
- Nothing a page answers is trusted. A plan takes `http` and `https`
  addresses with a host and no login, 2048 bytes and 256 pages at most;
  a marker is `[a-z][a-z0-9-]*`, 64 bytes at most; a viewport's side is
  1 to 16,384 and a device scale 0.25 to 8, in hundredths. A name is
  letters, digits, `.`, `_` and `-`, no dot first, 64 bytes at most,
  and no other element's of its page. A page marks 64 elements at most
  unless the plan says otherwise. No number is past 2²⁴. A capture is
  16,384 CSS pixels a side at most, the page `truncated` where it is
  larger. A capture is strict base64 of bytes that begin as a PNG does.
- A page that breaks a bound fails with a `Reason` (`timed_out`,
  `navigation`, `crashed`, `refused`, `bad_measure`, `bad_name`,
  `duplicate_name`, `too_many`, `bad_rect`, `bad_image`, or the reason
  a frame was refused for), and the run goes on. An element nothing
  wide or high (`zero_size`) or with nothing of it on the captured page
  (`off_page`) is kept and not shot, and any other is cut to the page. A
  connection that ends fails every page left as `closed`.
- `Driven` carries a run over a `socket::WebSockets` by the caller's
  `Clock` and `Timer`, the socket told to read no frame longer than the
  plan's. It connects to the browser's endpoint alone: the pages are
  loaded by the browser, from where the browser runs, so a plan made
  from a stranger's addresses needs the browser kept from what it must
  not reach.
- An `Address` is shown without its query, and a `Frame`, a `Page` and
  an `Element` by the length of what they hold. Behind the `problem`
  feature an `Error` and a `Reason` explain themselves as a `Problem`.
  Vectors under `vectors/browser/`, written by hand from the published
  protocols and not recorded from a browser.
- What each reason says is a message of the crate's catalog, and the byte or
  the page beside it a message around it.
- The TS package holds both protocols' frames and the run with its own
  code and answers the same vectors. Times are `Date`s, waits
  milliseconds, and a command's id a number, so a run sends up to
  2^53 − 1 of them. It leaves carrying a run over a socket to the
  caller: `Driven` is the crate's alone.
- Safari is not driven: it speaks neither protocol over a WebSocket of
  its own, only `safaridriver`'s HTTP.
- `lunarlight-shots`, a tool, is the run as a command. It starts the
  first Chrome, Chromium, Brave, Edge or Firefox the PATH holds, on macOS then
  the first app of one in `/Applications` or `~/Applications`, or the
  program `--binary` names, headless, on a profile it makes under the system's
  temporary directory and removes, and reads where the browser listens
  from the profile (`DevToolsActivePort`) or the browser's output; or it
  takes a running browser's `--endpoint`. It never downloads a browser.
- The library of `lunarlight-shots` has a `Tab` beside the run: gone to an
  address in, told of keys and of a composition, and asked for an
  expression, an event or the tree. Each wait is for one of those and has the
  time the tab was given, after which it names what did not come; none is a
  length of time. A test of a page drives it.
- The command's one connection is to `ws://` at a loopback host, through
  `egress-tokio`, held to a policy that lists that host alone and reaches
  it directly. It writes `page-<n>.png`, `page-<n>-<p>-<name>.png` and
  `manifest.json`, an address without its query, and exits `0`, `1`
  where a page was not shot, or `2` where it could not begin. The
  browser is killed and its profile removed on every return; a signal
  that ends the command ends it first.

## L2 `lunarlight-activitypub` (Rust + TS, ext)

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
- `Owned::kept` is a key the caller keeps from an earlier delivery, for
  whose owner it vouches: the key's id is one the rules take and the
  actor is on its origin, as for a confirmed one, and no document is
  read. `Owned::is_kept` tells the two apart, so that a delivery that
  does not hold under a kept key is checked with the key fetched again
  before it is refused.
- `Inbox` checks a `Delivery` in two steps, so that one that fails what can
  be seen of it costs no fetch: the signature covers the target, the host,
  the time it was made and `Digest` or `Content-Digest` (RFC 9530); it was
  made within the window of the clock; the `Host` is the inbox's own;
  every digest is the body's; then the key is held by the actor whose
  document lists it, the signature is the key's, and the activity names
  that actor as its own. The signature is read and checked by `signature`,
  through `crypto`'s `Verifier`, which is why the crate stands a rank
  above the engines that use none.
- A delivery that carries a `Signature-Input` is read by RFC 9421, with
  `signature`'s `message`, and one that does not by the draft RFC 9421
  came of, with its `cavage`. Of RFC 9421's, the first signature the field
  names is checked; it names its key in `keyid` (`keyless` where it does
  not) and says when it was made in `created`, which is taken within the
  window either way, however long its `expires` says it lasts. The
  inbox's demands are the draft's names, each standing for what RFC 9421
  calls it: `(request-target)` for `@method` and `@target-uri`, or
  `@path` and `@query` where the target has one; `host` for
  `@target-uri` or `@authority`; `date` and `(created)` for `created`;
  `(expires)` for `expires`; and `Content-Digest`, or a `Digest` covered
  in its place, for a body. An `alg` names an algorithm an actor's key
  signs with, or the delivery is refused before any fetch.
- A delivery that was verified has a `name`, a digest of what its key
  signed, RFC 9421's signature base or the draft's signing string, under
  a tag of its own, by which an inbox knows one it has seen. Nothing goes
  into it that no signature covers: an ECDSA signature has a second that
  holds as well, and the label, the header's `keyId` and `algorithm` are
  not signed. The actor is left out, as the body names one and its digest
  is signed. It is kept for twice the inbox's window.
- `outbox` writes a delivery as a request signed through a `Signer`, by
  RFC 9421 (`sign_message`, under the label `sig1`, over `@method`,
  `@target-uri`, `Content-Digest` and `Content-Type`, with `created` and
  `keyid`) or by the draft (`sign`); where an inbox refuses the one, its
  sender delivers again signed by the other. It reads the inbox's answer
  as an `Outcome`. `webfinger` (RFC 7033) and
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
- PHP's extension carries it under `Lunarlight\ActivityPub\`, with
  `WebFinger\` and `NodeInfo\` beneath: a signature checked and made with
  aws-lc under `crypto`'s keys, at the time the caller's clock tells, each
  request `http`'s `Request` and each answer its `Response`. A wait is in
  milliseconds. A `Signed` delivery holds its own copy of what came, so it
  is verified at the time it was checked.
- What each refusal says is a message of the crate's catalog, with the
  signature's own as an argument, and `said()` its id with its arguments.
