// The seam between the shots and the protocol a browser speaks: the few things a run asks of a
// browser, and what a frame came to for the one asked last.

import type { Reason } from './error.ts';
import type { Node } from './frame.ts';
import type { Rect, Wait } from './plan.ts';

/**
 * The function a page's marked elements are measured by, the same text in every run and for both
 * protocols.
 *
 * It is handed the marker and how many elements a run shoots as arguments, and nothing of a plan is
 * ever written into its text: a text that is one constant cannot be made to say something else by a
 * marker. It answers with JSON text of its own making, the page's size and for each marked element
 * its name and its box in whole CSS pixels of the document, the box grown to the pixels it touches.
 * It reads one element more than a run shoots, so that the reader sees there are too many without
 * the page deciding how long the answer is.
 *
 * A box is measured this way rather than by the DevTools Protocol's box model because one call
 * measures every element at one moment of the layout, where a call for each element measures each
 * at another; and because the same function serves both protocols, so there is one reader of its
 * answer to hold to its bounds. It runs in a world of its own, where a page's scripts cannot have
 * replaced what it calls.
 */
export const SCRIPT: string =
    'function(marker,most){var root=document.documentElement,body=document.body,' +
    'width=Math.max(root.scrollWidth,root.clientWidth,body?body.scrollWidth:0),' +
    'height=Math.max(root.scrollHeight,root.clientHeight,body?body.scrollHeight:0),' +
    "found=document.querySelectorAll('['+marker+']'),elements=[];for(var at=0;" +
    'at<found.length&&at<=most;at++){var box=found[at].getBoundingClientRect(),' +
    'left=Math.floor(box.left+window.scrollX),top=Math.floor(box.top+window.scrollY);' +
    'elements.push([String(found[at].getAttribute(marker)),left,top,' +
    'Math.ceil(box.right+window.scrollX)-left,Math.ceil(box.bottom+window.scrollY)-top]);' +
    '}return JSON.stringify({width:width,height:height,elements:elements});}';

/** The name of the world the measuring function runs in, apart from the page's own scripts. */
export const WORLD = 'lunarlight';

/**
 * The protocol a browser speaks over its WebSocket: `cdp`, the Chrome DevTools Protocol, which
 * Chrome, Chromium and Edge speak at the endpoint their remote debugging port names; or `bidi`,
 * WebDriver BiDi, which Firefox speaks at its remote debugging port, and a driver of any browser at
 * the endpoint its session names.
 */
export type Protocol = 'cdp' | 'bidi';

/** Every protocol, in the order Rust lists them. */
export const PROTOCOLS: readonly Protocol[] = ['cdp', 'bidi'];

/** A function called in the page, with a text or a whole number as each argument. */
export interface Call {
    readonly ask: 'call';
    readonly script: string;
    readonly arguments: readonly (string | number)[];
}

/** What a run asks of a browser. */
export type Ask =
    /** A tab of its own, with this viewport in CSS pixels and this many hundredths of a device pixel to each. */
    | {
          readonly ask: 'open';
          readonly width: number;
          readonly height: number;
          readonly scale: number;
      }
    /** The page at this address, loaded as far as the wait says. */
    | { readonly ask: 'load'; readonly url: string; readonly wait: Wait }
    /** This function of the package's, called with these arguments in a world of its own. */
    | Call
    /** How many closed shadow roots the page has. */
    | { readonly ask: 'closed' }
    /** A PNG of this rectangle of the document. */
    | { readonly ask: 'capture'; readonly rect: Rect }
    /** The tab closed. Nothing is waited for. */
    | { readonly ask: 'close' };

/** What a frame came to for the one thing a run asked last. */
export type Heard =
    /** Nothing yet: the frame is not for the run, or a step of several. */
    | { readonly heard: 'nothing' }
    /** It is done, and answers with nothing. */
    | { readonly heard: 'done' }
    /** It is done, with the text it answers with: what a function wrote, a count of closed shadow roots, or a capture in base64. */
    | { readonly heard: 'answer'; readonly text: string }
    /** It was not done. */
    | { readonly heard: 'refused'; readonly reason: Reason }
    /** The tab is gone. */
    | { readonly heard: 'gone' };

/** Nothing yet. */
export const NOTHING: Heard = { heard: 'nothing' };

/** It was not done, for `reason`. */
export function refused(reason: Reason): Heard {
    return { heard: 'refused', reason };
}

/** It is done, and answers with nothing. */
export const DONE: Heard = { heard: 'done' };

/** It is done, and answers with `text`. */
export function answer(text: string): Heard {
    return { heard: 'answer', text };
}

/** A browser's protocol, as a run speaks it. */
export interface Wire {
    /** The frames that begin `ask`, onto `out`. */
    ask(ask: Ask, out: string[]): void;
    /**
     * What the frame read as `root` came to, and the frames that go on with what was asked, onto
     * `out`.
     */
    heard(root: Node, out: string[]): Heard;
}
