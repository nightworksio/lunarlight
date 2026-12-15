// Where reading a page stopped, and why.

import { RefusedAt } from '@nightworksio/lunarlight-bytes';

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
const SAYS: Readonly<Record<StopKind, (limit: number) => string>> = {
    too_large: (limit) =>
        `the page is larger than ${String(limit)} ${limit === 1 ? 'byte' : 'bytes'}`,
    too_deep: (limit) => `the page nests its elements deeper than ${String(limit)}`,
    syntax: () => 'the page ends inside a tag',
};

/** What `kind` says of `limit`. */
export function stopSays(kind: StopKind, limit = 0): string {
    return SAYS[kind](limit);
}

/**
 * Where reading a page stopped: its kind, and the byte of the page's UTF-8 where the tag that
 * stopped it starts, or, for a page too large, the first byte past the limit. The blocks before it
 * are kept. It never quotes the page.
 */
export class PageStop extends RefusedAt<StopKind> {
    override readonly name = 'PageStop';

    /** @internal */
    constructor(kind: StopKind, at: number, limit = 0) {
        super(kind, SAYS[kind](limit), at);
    }
}
