// The run: for each page of a plan a tab of its own, the page loaded, measured and captured, as the
// Rust crate's `shots` module does, over the seam both protocols answer.

import { append, millisLater, millisOf, thrownAs } from '@nightworksio/lunarlight-shared';

import type { Address } from './address.ts';
import { BidiWire } from './bidi.ts';
import { CdpWire } from './cdp.ts';
import { BrowserError, type Reason } from './error.ts';
import { read } from './frame.ts';
import { type Element, type Page, measured, png } from './page.ts';
import type { Plan, Rect, Texts, Wait } from './plan.ts';
import { ACT, FIND, HIGHLIGHT } from './scripts.ts';
import { type Does, originOf } from './step.ts';
import { type Text, found } from './text.ts';
import { type Ask, type Heard, type Protocol, SCRIPT, type Wire } from './wire.ts';

/** A page that was not shot, and why. */
export interface Failed {
    /** Its number in the plan, from 0. */
    readonly index: number;
    readonly url: Address;
    readonly reason: Reason;
}

/** A step before the pages that was not carried out, and why. */
export interface Unprepared {
    /** Its number in the plan, from 0. */
    readonly step: number;
    readonly reason: Reason;
}

/** The milliseconds a run waits before it asks again for what a step waits for. */
export const POLL = 100;

/** What a run asks its caller to do, or hands it, in the order to carry them out. */
export type Effect =
    /** Send this text frame to the browser. */
    | { readonly act: 'send'; readonly frame: string }
    /** Call `tick` at this time, unless something arrives first. The last effect of a call, while the run goes on. */
    | { readonly act: 'wait'; readonly until: Date }
    /**
     * A step before the pages was not carried out, so no page is shot: each fails after this as
     * `not_prepared`.
     */
    | { readonly act: 'unprepared'; readonly unprepared: Unprepared }
    /** A page was shot. */
    | { readonly act: 'page'; readonly page: Page }
    /** A page was not shot. */
    | { readonly act: 'failed'; readonly failed: Failed }
    /** The run is over: every page was handed over, and nothing more comes. */
    | { readonly act: 'done' };

/** What is asked of a browser for a step to be carried out, the page of an address loaded as `wait` says, a
 * value filled in at `origin` alone. */
function asked(does: Does, wait: Wait, origin: string): Ask {
    const act = (...given: string[]): Ask => ({
        ask: 'call',
        script: ACT,
        arguments: [...given, origin],
    });
    switch (does.name) {
        case 'go':
            return { ask: 'load', url: does.address.expose(), wait };
        case 'fill':
            return act('fill', does.selector, does.value.expose());
        case 'address':
            return act('address', '', does.address.shown());
        default:
            return act(does.name, does.selector, '');
    }
}

/** Where a run is with the page it is at. */
type Stage =
    | { readonly at: 'idle' }
    | { readonly at: 'opening' }
    | { readonly at: 'loading' }
    | { readonly at: 'settling'; readonly until: number }
    | { readonly at: 'measuring' }
    | { readonly at: 'whole' }
    | { readonly at: 'element'; readonly element: number }
    /** This page is asked for its marked texts, which are shot as these say. */
    | { readonly at: 'finding'; readonly page: Page; readonly looked: Texts }
    /** The browser is asked for this page's closed shadow roots. */
    | { readonly at: 'sealing'; readonly page: Page }
    /** The box is drawn around the text of this number, and what is around it captured next. */
    | { readonly at: 'drawing'; readonly page: Page; readonly text: number; readonly around: Rect }
    | { readonly at: 'text'; readonly page: Page; readonly text: number }
    /**
     * The step of this number is carried out, and fails for `late` where the time is over before it
     * is answered: what the try before it was told.
     */
    | { readonly at: 'step'; readonly step: number; readonly late: Reason }
    /** The step of this number is asked for again at this time. */
    | {
          readonly at: 'pausing';
          readonly step: number;
          readonly until: number;
          /** What it fails for where the time is over first. */
          readonly late: Reason;
      }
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
    /** Whether the steps before the pages are done. */
    #prepared: boolean;
    #stage: Stage = { at: 'idle' };
    /** When the page the run is at fails for its time. */
    #due: number | undefined;
    /** The page the run is at, measured and not yet all shot. */
    #held: Page | undefined;

    /** A run of `plan` against a browser that speaks `protocol`. It does nothing until it is started. */
    constructor(plan: Plan, protocol: Protocol) {
        this.plan = plan;
        this.#prepared = plan.steps.length === 0;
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
        const stage = this.#stage;
        return (stage.at === 'settling' || stage.at === 'pausing') && due !== undefined
            ? Math.min(due, stage.until)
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
            heard = { heard: 'refused', reason: thrownAs(error, BrowserError).kind };
        }
        append(
            out,
            frames.map((sent): Effect => ({ act: 'send', frame: sent })),
        );
        switch (heard.heard) {
            case 'nothing':
                break;
            case 'refused':
                this.#refused(at, heard.reason, out);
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
        } else if (this.#stage.at === 'pausing' && this.#stage.until <= at) {
            this.#step(at, this.#stage.step, this.#stage.late, out);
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
        append(
            out,
            frames.map((frame): Effect => ({ act: 'send', frame })),
        );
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

    /**
     * What was asked last was refused for `reason`.
     *
     * A page that a step waits for may be between two documents, and has nothing a function is
     * called in then: it is asked again. A browser that does not say how many shadow roots are
     * closed is one that does not say.
     */
    #refused(now: number, reason: Reason, out: Effect[]): void {
        const stage = this.#stage;
        if (stage.at === 'step' && reason !== 'navigation') {
            this.#pause(now, stage.step, 'timed_out');
        } else if (stage.at === 'sealing') {
            this.#sealed(now, stage.page, undefined, out);
        } else {
            this.#fail(now, reason, out);
        }
    }

    /** The step numbered `step` asked for again in a while, and failed for `late` where its time is over. */
    #pause(now: number, step: number, late: Reason): void {
        this.#stage = { at: 'pausing', step, until: millisLater(now, POLL), late };
    }

    /**
     * The step numbered `at` carried out; or, where there is none, the tab closed and the first page
     * begun. It fails for `late` where its time is over before it is answered.
     */
    #step(now: number, at: number, late: Reason, out: Effect[]): void {
        const step = this.plan.steps[at];
        if (step === undefined) {
            this.#prepared = true;
            this.#ask({ ask: 'close' }, out);
            this.#begin(now, out);
            return;
        }
        this.#stage = { at: 'step', step: at, late };
        this.#ask(asked(step.does, this.plan.wait, originOf(this.plan.steps.slice(0, at))), out);
    }

    /**
     * The page the run is at failed for `reason`, and left; or, before the first, every page for a
     * step that was not carried out.
     */
    #fail(now: number, reason: Reason, out: Effect[]): void {
        if (!this.#prepared) {
            const stage = this.#stage;
            const { step, late } =
                stage.at === 'step' || stage.at === 'pausing' ? stage : { step: 0, late: reason };
            const told = reason === 'timed_out' ? late : reason;
            out.push({ act: 'unprepared', unprepared: { step, reason: told } });
            this.#ask({ ask: 'close' }, out);
            this.#failed(this.plan.urls.length, 'not_prepared', out);
            this.#finish(out);
            return;
        }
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
        const given = [this.plan.marker, this.plan.mostElements];
        this.#ask({ ask: 'call', script: SCRIPT, arguments: given }, out);
    }

    /** What was asked last is done: the tab is open, or the page loaded. */
    #done(now: number, out: Effect[]): void {
        const url = this.plan.urls[this.#at];
        if (!this.#prepared) {
            const next = this.#stage.at === 'step' ? this.#stage.step + 1 : 0;
            this.#step(now, next, 'timed_out', out);
        } else if (this.#stage.at === 'opening' && url !== undefined) {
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
        } else if (stage.at === 'step') {
            if (text === 'done') {
                this.#step(now, stage.step + 1, 'timed_out', out);
            } else if (text === 'absent') {
                this.#pause(now, stage.step, 'timed_out');
            } else if (text === 'elsewhere') {
                this.#pause(now, stage.step, 'elsewhere');
            } else {
                this.#fail(now, 'unfit', out);
            }
        } else if (stage.at === 'finding') {
            this.#found(now, stage.page, stage.looked, text, out);
        } else if (stage.at === 'sealing') {
            this.#sealed(now, stage.page, Number(text), out);
        } else if (stage.at === 'drawing') {
            this.#stage = { at: 'text', page: stage.page, text: stage.text };
            this.#ask({ ask: 'capture', rect: stage.around }, out);
        } else {
            this.#shot(now, text, out);
        }
    }

    /** A capture, `text` in base64, kept, and the next thing captured. */
    #shot(now: number, text: string, out: Effect[]): void {
        const stage = this.#stage;
        const shot = png(text);
        const page = this.#held;
        if (shot === undefined || page === undefined) {
            this.#fail(now, 'bad_image', out);
        } else if (stage.at === 'text') {
            const texts = stage.page.texts.map((one, at): Text =>
                at === stage.text ? { ...one, png: shot } : one,
            );
            this.#shootText(now, { ...stage.page, texts }, stage.text + 1, out);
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
        if (rect !== undefined) {
            this.#stage = { at: 'element', element: next };
            this.#ask({ ask: 'capture', rect }, out);
        } else if (this.plan.texts === undefined) {
            this.#handed(now, page, out);
        } else {
            this.#stage = { at: 'finding', page, looked: this.plan.texts };
            const given = [this.plan.texts.most];
            this.#ask({ ask: 'call', script: FIND, arguments: given }, out);
        }
    }

    /** `page` handed over, and left. */
    #handed(now: number, page: Page, out: Effect[]): void {
        out.push({ act: 'page', page });
        this.#leave(now, out);
    }

    /**
     * The marked texts `page` answered with kept, and the browser asked for what they were not
     * looked for in.
     */
    #found(now: number, page: Page, looked: Texts, text: string, out: Effect[]): void {
        const read = found(text, page, looked.most, looked.margin, this.plan.limits);
        if (typeof read === 'string') {
            this.#fail(now, read, out);
            return;
        }
        this.#stage = { at: 'sealing', page: { ...page, ...read } };
        this.#ask({ ask: 'closed' }, out);
    }

    /** How many shadow roots are closed kept, where the browser said, and the first text shot. */
    #sealed(now: number, page: Page, closedRoots: number | undefined, out: Effect[]): void {
        const passedOver = page.passedOver && { ...page.passedOver, closedRoots };
        this.#shootText(now, { ...page, passedOver }, 0, out);
    }

    /**
     * The box drawn around the next text of `page` from `from` on, or the page handed over where
     * every one is shot.
     */
    #shootText(now: number, page: Page, from: number, out: Effect[]): void {
        const next = page.texts.findIndex((text, at) => at >= from && text.skipped === undefined);
        const text = page.texts[next];
        if (text === undefined) {
            this.#handed(now, page, out);
            return;
        }
        this.#stage = { at: 'drawing', page, text: next, around: text.around };
        const { x, y, width, height } = text.rect;
        this.#ask({ ask: 'call', script: HIGHLIGHT, arguments: [x, y, width, height] }, out);
    }
}
