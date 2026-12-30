// What a run does before its pages, a sign-in most of all, as the Rust crate's `step` module does.

import { utf8 } from '@nightworksio/lunarlight-shared';
import type { Secret } from '@nightworksio/lunarlight-secret';
import { Url } from '@nightworksio/lunarlight-url';

import { Address } from './address.ts';
import { BrowserError } from './error.ts';

/** The most bytes of a step's selector, in UTF-8. */
export const MOST_SELECTOR = 1024;
/** The most steps a plan takes. */
export const MOST_STEPS = 64;

/**
 * What a step does, by its name in every language, and to what: the element `selector` finds, or the
 * address it goes to or waits to be at.
 */
export type Does =
    | { readonly name: 'go' | 'address'; readonly address: Address }
    | { readonly name: 'fill'; readonly selector: string; readonly value: Secret }
    | { readonly name: 'click' | 'wait'; readonly selector: string };

/**
 * One thing done in a tab before the pages are shot.
 *
 * A step that names an element waits for it to be there and shown, within the time a page has. The
 * selector is CSS, and finds an element in an open shadow root too. An inspection of a step shows no
 * value of a field, which is a `Secret`, and no query of an address.
 */
export class Step {
    readonly does: Does;

    private constructor(does: Does) {
        this.does = does;
    }

    /**
     * The tab gone to `url`, and the page loaded as far as the plan waits for one.
     *
     * @throws {BrowserError} `bad_url` for an address a plan does not take.
     */
    static go(url: string): Step {
        return new Step({ name: 'go', address: addressOf(url) });
    }

    /**
     * The field `into` filled with `value`, in place of what is in it, as by somebody who types, on a
     * page of the origin the steps last went to or waited to be at. A page that leads elsewhere to
     * be signed in to is waited for there by {@link Step.waitAt} first, and one that does so unasked
     * is told nothing.
     *
     * Every value is held as a secret, a name or an address too, so that no plan has to tell which
     * one is.
     *
     * @throws {BrowserError} `bad_selector` for a selector of nothing or one longer than
     * {@link MOST_SELECTOR}.
     */
    static fill(into: string, value: Secret): Step {
        return new Step({ name: 'fill', selector: selectorOf(into), value });
    }

    /**
     * The element `on` clicked, once it can be.
     *
     * @throws {BrowserError} `bad_selector`, as {@link Step.fill}.
     */
    static click(on: string): Step {
        return new Step({ name: 'click', selector: selectorOf(on) });
    }

    /**
     * The element `there` waited for, until it is there and shown.
     *
     * @throws {BrowserError} `bad_selector`, as {@link Step.fill}.
     */
    static waitFor(there: string): Step {
        return new Step({ name: 'wait', selector: selectorOf(there) });
    }

    /**
     * The tab waited for until it is at `url`, whatever its query and its fragment are.
     *
     * @throws {BrowserError} `bad_url`, as {@link Step.go}.
     */
    static waitAt(url: string): Step {
        return new Step({ name: 'address', address: addressOf(url) });
    }
}

/** `selector`, where it is one a step takes. */
function selectorOf(selector: string): string {
    if (selector.trim() === '' || utf8(selector).length > MOST_SELECTOR) {
        throw new BrowserError('bad_selector');
    }
    return selector;
}

/** `url`, where it is one a run takes. */
function addressOf(url: string): Address {
    const address = Address.read(url);
    if (address === undefined) {
        throw new BrowserError('bad_url');
    }
    return address;
}

/**
 * `steps`, where a plan takes them: they begin by going somewhere and end by waiting, and each
 * value is filled in on a host it may go to, the one the tab was last sent to or waited for at.
 *
 * @throws {BrowserError} `bad_steps` or `misdirected`.
 */
export function prepared(steps: readonly Step[]): readonly Step[] {
    const names = steps.map((step) => step.does.name);
    const begins = names.slice(0, 1).every((name) => name === 'go');
    const ends = names.slice(-1).every((name) => name !== 'fill' && name !== 'click');
    if (!begins || !ends || steps.length > MOST_STEPS) {
        throw new BrowserError('bad_steps');
    }
    steps.forEach(({ does }, index) => {
        if (does.name !== 'fill') {
            return;
        }
        const at = Url.parse(originOf(steps.slice(0, index)));
        if (does.value.misdirected(at.host()?.text, at.scheme() === 'https') !== undefined) {
            throw new BrowserError('misdirected');
        }
    });
    return [...steps];
}

/** The origin the last of `steps` that says so leaves the tab at. */
export function originOf(steps: readonly Step[]): string {
    const said = steps.flatMap(({ does }) => ('address' in does ? [does.address] : []));
    // One is asked for, and a list of one is written as what it holds.
    return String(said.slice(-1).map((at) => Url.parse(at.expose()).origin()));
}
