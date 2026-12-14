// Where reading a page stopped, and why.

import { RefusedAt } from '@nightworksio/lunarlight-bytes';

/**
 * Why a page was read no further, by the name the Rust crate's `xml` reader gives it: `too_deep`
 * where its elements nest deeper than the options allow, and `syntax` where the page ends inside a
 * tag, which a browser drops with every byte after its `<`.
 */
export type StopKind = 'too_deep' | 'syntax';

/** What each kind says, as the `xml` crate says it. */
const SAYS: Readonly<Record<StopKind, (limit: number) => string>> = {
    too_deep: (limit) => `elements are nested deeper than ${String(limit)}`,
    syntax: () => 'the markup is not written as XML writes it',
};

/**
 * Where reading a page stopped: its kind, and the byte of the page's UTF-8 where the tag that
 * stopped it starts. The blocks before it are kept. It never quotes the page.
 */
export class PageStop extends RefusedAt<StopKind> {
    override readonly name = 'PageStop';

    /** @internal */
    constructor(kind: StopKind, at: number, limit = 0) {
        super(kind, SAYS[kind](limit), at);
    }
}
