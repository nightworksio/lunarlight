# lunarlight-shots

Screenshots of the marked elements of web pages, taken by a browser on
this machine, as one command, `lunarlight-shots`.

A design review, a visual test and a manual's pictures want the same of
a browser: this page, whole, and each part somebody marked, cut out.
The page marks a part with an attribute whose value names it, `<section
data-shot="hero">`, and the command writes a PNG of each page, a PNG of
each part, and a manifest that says which file is what.

```text
lunarlight-shots --out shots https://app.example/pricing
lunarlight-shots --out shots --browser firefox --viewport 390x844 --scale 300 https://app.example/
lunarlight-shots --out shots --endpoint ws://127.0.0.1:9222/devtools/browser/<id> https://app.example/
```

## The browser

`--browser` is `chrome` (the default), `chromium`, `edge` or `firefox`.
The command starts the first of the browser's programs the PATH holds,
or the one `--binary` names, headless, on a profile made for the run
in the system's directory of temporary files, which only its owner may
enter.

The browser listens on a port of the system's choosing, on this
machine alone, and says where: the Chromium family in its profile, and
Firefox in its output. When the run is over, or cannot begin, the
browser is killed and its profile removed. A signal that ends the
command itself ends it before it can do so.

No browser is downloaded: one that is not installed is not found, and
the command says so. On a system that keeps its browsers off the PATH,
`--binary` names the program.

`--endpoint` names a browser that is running already, in place of one
started here, at a `ws://` address on this machine. It speaks its
browser's own protocol, the Chrome `DevTools` Protocol for the Chromium
family and `WebDriver` `BiDi` for Firefox, unless `--protocol` says `cdp`
or `bidi`.

Safari is not driven: it has no WebSocket of its own to drive it over,
only its driver's HTTP.

## What the command connects to

One address: the browser's own WebSocket, at `127.0.0.1`, `localhost`
or the loopback address of IPv6. The connection is held to a policy that lists that host
and no other and reaches it directly, whatever proxy the environment
names, and the address is sent in cleartext, which is how a browser on
this machine is reached. The command never fetches a page itself.

**The browser loads the addresses it is given**, from where it runs: a
server on this machine or its network is as near to it as the internet
is. Addresses a stranger wrote need the browser itself kept from what
it must not reach, by a network of its own or a proxy, since nothing
here stands between the browser and a page.

## The files

`page-<n>.png` is the page numbered `n`, from zero, whole, and
`page-<n>-<p>-<name>.png` its `p`th marked element, by the name its
attribute gives it. A name is letters, digits, `.`, `_` and `-`, so no
name leads out of the directory.

`manifest.json` lists each page with
its address, its size, whether it was cut short at 16,384 pixels, its
file and its elements, each with its rectangle and its file, or with
why it was not shot (`zero_size` or `off_page`); and each page that
was not shot, with the reason. An address is written without its
query, which may hold a token.

## A tab of its own

The library holds what the command is made of, and beside it a `Tab`
of a browser it started: gone to an address in, told of keys and of a
composition as a person's keyboard tells it, and asked what a screen
reader is handed. A test of a page drives it, each wait for a thing that
happens.

## The exit code

`0` where every page was shot and written, `1` where a page was not,
the browser was lost or a file could not be written, and `2` where the
command could not begin: its arguments, its output directory, its
browser or its connection.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
