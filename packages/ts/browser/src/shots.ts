// The run: for each page of a plan a tab of its own, the page loaded, measured and captured, as the
// Rust crate's `shots` module does, over the seam both protocols answer.

import { millisLater, millisOf } from '@nightworksio/lunarlight-bytes';

import { BidiWire } from './bidi.ts';
import { CdpWire } from './cdp.ts';
import type { BrowserError, Reason } from './error.ts';
import { read } from './frame.ts';
import { type Element, type Page, measured, png } from './page.ts';
import type { Address, Plan, Rect } from './plan.ts';
import type { Ask, Heard, Protocol, Wire } from './wire.ts';

/** A page that was not shot, and why. */
export interface Failed {
    /** Its number in the plan, from 0. */
    readonly index: number;
    readonly url: Address;
    readonly reason: Reason;
}

/** What a run asks its caller to do, or hands it, in the order to carry them out. */
export type Effect =
    /** Send this text frame to the browser. */
    | { readonly act: 'send'; readonly frame: string }
    /** Call `tick` at this time, unless something arrives first. The last effect of a call, while the run goes on. */
    | { readonly act: 'wait'; readonly until: Date }
    /** A page was shot. */
    | { readonly act: 'page'; readonly page: Page }
    /** A page was not shot. */
    | { readonly act: 'failed'; readonly failed: Failed }
    /** The run is over: every page was handed over, and nothing more comes. */
    | { readonly act: 'done' };

/** Where a run is with the page it is at. */
type Stage =
    | { readonly at: 'idle' }
    | { readonly at: 'opening' }
    | { readonly at: 'loading' }
    | { readonly at: 'settling'; readonly until: number }
    | { readonly at: 'measuring' }
    | { readonly at: 'whole' }
    | { readonly at: 'element'; readonly element: number }
    | { readonly at: 'done' };

/**
 * A run of a {@link Plan} against one browser, over one connection.
 *
 * The caller opens the WebSocket, calls `start`, sends each `send`, hands over each text frame it
 * receives with `received`, calls `tick` at the time `deadline` names, and says with `closed` that
 * the connection ended. Nothing waits inside a run.
 */
export class Shots {
    readonly plan: Plan;
    readonly #wire: Wire;
    /** The number of the page the run is at. */
    #at = 0;
    #stage: Stage = { at: 'idle' };
    /** When the page the run is at fails for its time. */
    #due: number | undefined;
    /** The page the run is at, measured and not yet all shot. */
    #held: Page | undefined;

    /** A run of `plan` against a browser that speaks `protocol`. It does nothing until it is started. */
    constructor(plan: Plan, protocol: Protocol) {
        this.plan = plan;
        this.#wire = protocol === 'cdp' ? new CdpWire() : new BidiWire();
    }

    /**
     * When it next wants `tick`: when the page it is at has settled, or fails for its time. Nothing
     * before it starts and once it is over.
     */
    deadline(): Date | undefined {
        const at = this.#deadline();
        return at === undefined ? undefined : new Date(at);
    }

    #deadline(): number | undefined {
        const due = this.#due;
        return this.#stage.at === 'settling' && due !== undefined
            ? Math.min(due, this.#stage.until)
            : due;
    }

    /**
     * The effects of starting at `now`: the first page's tab asked for. A run that was started
     * already only waits.
     */
    start(now: Date): Effect[] {
        const out: Effect[] = [];
        if (this.#stage.at === 'idle') {
            this.#begin(millisOf(now), out);
        }
        return this.#waiting(out);
    }

    /**
     * The effects of the text frame `frame` received at `now`.
     *
     * A frame that cannot be read fails the page the run is at, with the reason it was refused for:
     * a run cannot tell whether it was the answer it waits for. One received once the page's time
     * is over is not read, and the page fails for its time.
     */
    received(now: Date, frame: string): Effect[] {
        const at = millisOf(now);
        if (this.#late(at)) {
            return this.tick(now);
        }
        const out: Effect[] = [];
        if (this.#stage.at === 'idle' || this.#stage.at === 'done') {
            return out;
        }
        const frames: string[] = [];
        let heard: Heard;
        try {
            heard = this.#wire.heard(read(frame, this.plan.limits), frames);
        } catch (error) {
            // Nothing else is thrown: a frame that is not read is refused as a `BrowserError`.
            heard = { heard: 'refused', reason: (error as BrowserError).kind };
        }
        out.push(...frames.map((sent): Effect => ({ act: 'send', frame: sent })));
        switch (heard.heard) {
            case 'nothing':
                break;
            case 'refused':
                this.#fail(at, heard.reason, out);
                break;
            case 'gone':
                this.#fail(at, 'crashed', out);
                break;
            case 'done':
                this.#done(at, out);
                break;
            case 'answer':
                this.#answered(at, heard.text, out);
                break;
        }
        return this.#waiting(out);
    }

    /**
     * The effects of the time being `now`: the page the run is at failed where its time is over, or
     * measured where it has settled.
     */
    tick(now: Date): Effect[] {
        const at = millisOf(now);
        const out: Effect[] = [];
        if (this.#late(at)) {
            this.#fail(at, 'timed_out', out);
        } else if (this.#stage.at === 'settling' && this.#stage.until <= at) {
            this.#measure(out);
        }
        return this.#waiting(out);
    }

    /**
     * The effects of the connection ending: the page the run is at and every page after it failed
     * as `closed`, and the end.
     */
    closed(): Effect[] {
        const out: Effect[] = [];
        if (this.#stage.at === 'done') {
            return out;
        }
        this.#failed(this.plan.urls.length, 'closed', out);
        this.#finish(out);
        return out;
    }

    /** Whether the time of the page the run is at is over at `now`. */
    #late(now: number): boolean {
        return this.#due !== undefined && this.#due <= now;
    }

    /** `out`, with the wait that ends every call of a run that goes on. */
    #waiting(out: Effect[]): Effect[] {
        const until = this.deadline();
        if (until !== undefined) {
            out.push({ act: 'wait', until });
        }
        return out;
    }

    /** `ask` asked of the browser, its frames onto `out` as effects. */
    #ask(ask: Ask, out: Effect[]): void {
        const frames: string[] = [];
        this.#wire.ask(ask, frames);
        out.push(...frames.map((frame): Effect => ({ act: 'send', frame })));
    }

    /** The run over. */
    #finish(out: Effect[]): void {
        this.#stage = { at: 'done' };
        this.#due = undefined;
        this.#held = undefined;
        out.push({ act: 'done' });
    }

    /** The page the run is at begun, in a tab of its own; or the run over where there is none. */
    #begin(now: number, out: Effect[]): void {
        if (this.#at >= this.plan.urls.length) {
            this.#finish(out);
            return;
        }
        this.#due = millisLater(now, this.plan.within);
        this.#stage = { at: 'opening' };
        const [width, height] = this.plan.viewport;
        this.#ask({ ask: 'open', width, height, scale: this.plan.scale }, out);
    }

    /** The page the run is at and those after it, before the one numbered `end`, failed. */
    #failed(end: number, reason: Reason, out: Effect[]): void {
        const from = this.#at;
        this.plan.urls.slice(from, end).forEach((url, past) => {
            out.push({ act: 'failed', failed: { index: from + past, url, reason } });
        });
    }

    /** The page the run is at failed for `reason`, and left. */
    #fail(now: number, reason: Reason, out: Effect[]): void {
        this.#failed(this.#at + 1, reason, out);
        this.#leave(now, out);
    }

    /** The tab closed, and the next page begun. */
    #leave(now: number, out: Effect[]): void {
        this.#ask({ ask: 'close' }, out);
        this.#held = undefined;
        this.#at += 1;
        this.#begin(now, out);
    }

    /** The measuring function called. */
    #measure(out: Effect[]): void {
        this.#stage = { at: 'measuring' };
        this.#ask({ ask: 'measure', marker: this.plan.marker, most: this.plan.mostElements }, out);
    }

    /** What was asked last is done: the tab is open, or the page loaded. */
    #done(now: number, out: Effect[]): void {
        const url = this.plan.urls[this.#at];
        if (this.#stage.at === 'opening' && url !== undefined) {
            this.#stage = { at: 'loading' };
            this.#ask({ ask: 'load', url: url.expose(), wait: this.plan.wait }, out);
        } else if (this.plan.settle === 0) {
            this.#measure(out);
        } else {
            this.#stage = { at: 'settling', until: millisLater(now, this.plan.settle) };
        }
    }

    /** What was asked last is done, and answers with `text`: a measure, or a capture. */
    #answered(now: number, text: string, out: Effect[]): void {
        const stage = this.#stage;
        const url = this.plan.urls[this.#at];
        if (stage.at === 'measuring' && url !== undefined) {
            this.#measured(now, url, text, out);
            return;
        }
        const shot = png(text);
        const page = this.#held;
        if (shot === undefined || page === undefined) {
            this.#fail(now, 'bad_image', out);
        } else if (stage.at === 'element') {
            const elements = page.elements.map((element, at): Element =>
                at === stage.element ? { ...element, png: shot } : element,
            );
            this.#shoot(now, { ...page, elements }, stage.element + 1, out);
        } else {
            this.#shoot(now, { ...page, png: shot }, 0, out);
        }
    }

    /** The page measured as `text` says, and the whole of it captured. */
    #measured(now: number, url: Address, text: string, out: Effect[]): void {
        const page = measured(this.#at, url, text, this.plan.mostElements, this.plan.limits);
        if (typeof page === 'string') {
            this.#fail(now, page, out);
            return;
        }
        this.#stage = { at: 'whole' };
        const whole: Rect = { x: 0, y: 0, width: page.width, height: page.height };
        this.#ask({ ask: 'capture', rect: whole }, out);
        this.#held = page;
    }

    /**
     * The next element of `page` from `from` on captured, or the page handed over where every one
     * is.
     */
    #shoot(now: number, page: Page, from: number, out: Effect[]): void {
        this.#held = page;
        const next = page.elements.findIndex(
            (element, at) => at >= from && element.skipped === undefined,
        );
        // Where none is left, `next` is before the first, and there is no rectangle there.
        const rect = page.elements[next]?.rect;
        if (rect === undefined) {
            out.push({ act: 'page', page });
            this.#leave(now, out);
            return;
        }
        this.#stage = { at: 'element', element: next };
        this.#ask({ ask: 'capture', rect }, out);
    }
}
