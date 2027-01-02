# @nightworksio/lunarlight-browser

A browser driven over the Chrome DevTools Protocol or WebDriver BiDi as
state machines that do no I/O, and screenshots of a page's marked elements
and marked texts on top, with the WebSocket and the timer left to the caller.

It holds a run as the Rust crate `lunarlight-browser` does, and the shared
vectors in `vectors/browser` hold both to that. It needs
`@nightworksio/lunarlight-shared`, `-encoding`, `-json`, `-secret`,
`-textmark` and `-url`, and nothing of Node's: it runs in a Worker as it does in Node.

```ts
import { type Effect, Plan, Shots } from '@nightworksio/lunarlight-browser';

const plan = new Plan(['https://app.example/pricing'], { marker: 'data-shot' });
const shots = new Shots(plan, 'cdp');
const act = (effects: Effect[]) => {
    for (const effect of effects) {
        // `send`: send `effect.frame` as a text frame; `wait`: call
        // `tick` at `effect.until`; `page`: a page, whole, and each
        // element's PNG; `failed`: a page and why; `unprepared`: the
        // step that was not carried out; `done`: close.
    }
};
act(shots.start(new Date()));
// Each text frame: act(shots.received(new Date(), text));
// At the time it waits until: act(shots.tick(new Date()));
// When the socket ends: act(shots.closed());
```

The page marks what it wants shot with an attribute, whose value names the
shot: `<section data-shot="hero">`.

- `cdp` holds the DevTools Protocol's frames, which Chrome, Chromium and
  Edge speak, and `bidi` WebDriver BiDi's, which Firefox speaks, and a
  driver of any browser. `command` writes one and `message` reads one that
  `read` took within its `Limits`.
- `cdp` tries a page as a person does too: `press` a `keystroke` such as
  `Shift+Tab`, `compose` and `insert` a text by an input method, and read by
  `exposed` what the browser hands to a screen reader for `tree`.
- `Shots` is the run, written once over both. For each page of a `Plan` it
  opens a tab of its own, sets the viewport and the device scale, goes to
  the page and waits for it as the plan says, measures the marked elements
  with one fixed function that is handed the marker as an argument,
  captures the whole page and then each element with a clip of its own,
  and closes the tab. The effects and the results are the same whichever
  protocol is spoken.
- Nothing a page answers is trusted. An address is `http` or `https` and
  has no login; a name is letters, digits, `.`, `_` and `-`, begins with
  no dot and is 64 long at most; a count, a rectangle and a frame are each
  within a bound; and a capture is strict base64 of a PNG. A page that
  breaks one fails with a `Reason`, and the run goes on to the next page.
- With `texts` a plan has each page looked through for the texts that carry
  a name in the markers of `@nightworksio/lunarlight-textmark`, and each that
  is seen is shot with a box around it. `passedOver` counts what was not
  looked into: frames of another origin, closed shadow roots, and markers a
  page cut or changed.
- With `steps` each `Step` is carried out first, once, in a tab of its own:
  `Step.go`, `fill`, `click`, `waitFor` and `waitAt`, as a sign-in is. What a
  field is filled with is a `Secret`, and one bound to its hosts is filled in
  nowhere else. A step that cannot be carried out ends the run with
  `unprepared`.
- An element nothing wide or high, or with nothing of it on the captured
  page, is kept with `skipped` saying which, and is not shot. A page
  longer or wider than 16,384 pixels is captured up to there and says
  `truncated`.

The browser loads each address it is given, from where the browser runs, a
server on its own network included. A plan made from what a stranger wrote
needs the browser itself kept from what it must not reach.

An `Address` shows itself without its query, which may hold a token:
`expose()` hands over the whole of it. Times are `Date`s and waits
milliseconds, and a device scale is in hundredths. A command's id is a
number, so a run sends up to 2^53 − 1 of them. Safari is not driven: it
speaks neither protocol over a WebSocket of its own.

This package is TypeScript alone: a run is a few comparisons for each
frame, and the wasm module does not carry it. It has the run and leaves
carrying it over a socket to the caller, which the Rust crate's `Driven`
does there.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
