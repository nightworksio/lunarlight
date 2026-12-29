# lunarlight-shots

Tools, host: screenshots of the marked elements of web pages, taken by a
browser on this machine, as one command, `lunarlight-shots`.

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

`--browser` is `chrome` (the default), `chromium`, `brave`, `edge` or
`firefox`.
The command starts the first of the browser's programs the PATH holds,
or the one `--binary` names, headless, on a profile made for the run
in the system's directory of temporary files, which only its owner may
enter.

The browser listens on a port of the system's choosing, on this
machine alone, and says where: the Chromium family in its profile, and
Firefox in its output. When the run is over, or cannot begin, the
browser is killed and its profile removed. A signal that ends the
command itself ends it before it can do so.

On macOS, where an app keeps its program off the PATH, a browser the
PATH does not hold is looked for as its app in `/Applications` and
then in the user's own `~/Applications`: `Google Chrome.app`,
`Chromium.app`, `Brave Browser.app`, `Microsoft Edge.app` or
`Firefox.app`.

No browser is downloaded: one that is not installed is not found, and
the command says so. On a system that keeps its browsers elsewhere,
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

## The texts of a page

With `--texts` a page is looked through for the texts that carry a name
in the markers of `lunarlight-textmark`, which an application puts
around its translations, so that a translator is shown where on a page
each one is.

`page-<n>-text-<p>.png` is the `p`th of them, with a box drawn around
it and as many pixels of the page around that as the option says.

The manifest lists each with its name, its place (`text`, or the
attribute it is in), its rectangle and that of its picture, whether the
page shows it `whole`, and its file or why it has none, which may be
that it is `hidden`.

What was not looked into is counted under `passed_over`: the frames of
another origin, the closed shadow roots (`null` where the browser does not
say), and the markers a page cut or changed.

## Before the pages

`--steps` names a file of what is done first, once, in a tab of its own:

```json
[
  { "go": "https://app.example/login" },
  { "fill": "#email", "with": "APP_EMAIL" },
  { "fill": "#password", "with": "APP_PASSWORD" },
  { "click": "button[type=submit]" },
  { "at": "https://app.example/home" }
]
```

`fill` names a variable of the environment, and the file never holds a
value; what is read goes to the browser alone, and to no output, error
or file.

An element is waited for until it is there and shown, `wait` waits for
one and does nothing to it, and `at` waits for an address, whatever its
query is.

The last step is one of those that wait, so that the sign-in is done
before the tab is closed. A step that cannot be carried out ends the
run, and the manifest says which under `unprepared`.

A value is typed into a page of the address the steps last went to or
waited at, and into no other: where an application leads to a sign-in on
another host, an `at` for that host comes before the `fill`. Whoever writes
the file says which variable goes where, so it is trusted as the command
line is.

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
