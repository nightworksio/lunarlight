/**
 * A browser driven over the Chrome DevTools Protocol or WebDriver BiDi as state machines that do no
 * I/O, and screenshots of a page's marked elements and marked texts on top, as the Rust crate `lunarlight-browser`
 * holds them, answering the shared vectors of `vectors/browser/` alike.
 *
 * A design review, a visual test and a manual's pictures all want the same thing of a browser: this
 * page, whole, and each of the parts somebody marked, cut out. A browser does it, told over a
 * WebSocket, in one of two protocols, a command at a time; and whatever tells it has to keep ids,
 * sessions and tabs apart, wait for a page that may never load, and trust nothing the page says of
 * itself. Here that is answered once, with the WebSocket and the timer left to the caller, so the
 * same run is carried in Node, in a Worker and in a test that hands it frames.
 *
 * - {@link cdp}: the Chrome DevTools Protocol's frames, which Chrome, Chromium and Edge speak. A page
 *   is tried by it as by a person: a key pressed, a text composed by an input method, and the role,
 *   name and states of each element as a screen reader is handed them.
 * - {@link bidi}: WebDriver BiDi's frames, which Firefox speaks, and a driver of any browser.
 * - {@link Shots}: the run. For each page of a {@link Plan} it opens a tab of its own, sets the
 *   viewport and the device scale, goes to the page and waits for it as the plan says, measures the
 *   marked elements, captures the whole page and then each element with a clip of its own, and
 *   closes the tab. The effects and the results are the same whichever protocol is spoken.
 *
 * With `texts` a plan has each page looked through for the texts that carry a name in the markers of
 * `lunarlight-textmark`, and each that is seen is shot with a box around it, so that a translator is
 * shown where on a page the text of a key is. What was not looked into is counted: the frames of
 * another origin, the closed shadow roots and the markers a page cut or changed.
 *
 * With `steps` each {@link Step} is carried out first, once, in a tab of its own, as a sign-in is.
 * What a field is filled with is a `Secret`, in the frame that fills it and nowhere else, and one
 * that is bound to its hosts is refused with the plan where the tab was last sent to another.
 *
 * Safari speaks neither protocol over a WebSocket of its own: it is driven through `safaridriver`'s
 * HTTP, which this package does not speak.
 *
 * A page is loaded by the browser, from wherever the browser runs, a server on its own network
 * included: a plan made from what a stranger wrote needs the browser itself kept from what it must
 * not reach. Nothing a page answers is trusted: an address is `http` or `https`, a name, a count, a
 * rectangle and a frame are each within a bound, and a capture is strict base64 of a PNG. A page
 * that breaks one fails with a {@link Reason}, and the run goes on to the next page in a new tab.
 *
 * An {@link Address} shows itself without its query, which may hold a token.
 */

export { Address, MOST_URL } from './address.ts';
export * as bidi from './bidi-frames.ts';
export * as cdp from './cdp-frames.ts';
export { BrowserError, REASONS, type Reason, says } from './error.ts';
export { BYTES, DEPTH, Limits, type Message, type Node, read } from './frame.ts';
export { type Element, type Page, SIGNATURE, SKIPPED, type Skipped } from './page.ts';
export {
    LEAST_SCALE,
    MARGIN,
    MARKER,
    MOST_COORDINATE,
    MOST_ELEMENTS,
    MOST_MARGIN,
    MOST_MARKER,
    MOST_NAME,
    MOST_PAGES,
    MOST_SCALE,
    MOST_SIDE,
    MOST_TEXTS,
    type Options,
    Plan,
    type Rect,
    SCALE,
    type Texts,
    VIEWPORT,
    WAITS,
    WITHIN,
    type Wait,
    isMarker,
    isName,
} from './plan.ts';
export { ACT, FIND, HIGHLIGHT, HOSTS } from './scripts.ts';
export { type Effect, type Failed, POLL, Shots, type Unprepared } from './shots.ts';
export { type Does, MOST_SELECTOR, MOST_STEPS, Step } from './step.ts';
export { PLACES, type PassedOver, type Place, type Text } from './text.ts';
export { PROTOCOLS, type Protocol, SCRIPT, WORLD } from './wire.ts';
