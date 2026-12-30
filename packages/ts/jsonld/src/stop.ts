// Where reading a page stopped, and why.

import { RefusedAt } from '@nightworksio/lunarlight-shared';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a page was read no further, by the name it has in every language: `too_large` where it has
 * more bytes than the limits read, and none of it was read; `too_deep` where its elements nest
 * deeper than they read; and `syntax` where the page ends inside a tag, which a browser drops with
 * every byte after its `<`.
 */
export type StopKind = 'too_large' | 'too_deep' | 'syntax';

/** Every kind, in the order the Rust crate lists them. */
export const STOP_KINDS: readonly StopKind[] = ['too_large', 'too_deep', 'syntax'];

/** What each kind says of the limit it passed, as the Rust crate says it. */
const SAID: Readonly<Record<StopKind, (limit: number) => Message>> = {
    too_large: messages.stopTooLarge,
    too_deep: messages.stopTooDeep,
    syntax: () => messages.stopSyntax(),
};

/** What `kind` says of `limit`. */
export function stopSays(kind: StopKind, limit = 0): string {
    return SAID[kind](limit).english;
}

/**
 * Where reading a page stopped: its kind, and the byte of the page's UTF-8 where the tag that
 * stopped it starts, or, for a page too large, the first byte past the limit. The blocks before it
 * are kept. It never quotes the page.
 */
export class PageStop extends RefusedAt<StopKind> implements Says {
    override readonly name = 'PageStop';
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: StopKind, at: number, limit = 0) {
        const fault = SAID[kind](limit);
        super(kind, fault.english, at);
        this.said = messages.atByte(fault, at).said;
    }
}
