// Why a page of HTML is read no further, by the name each reason has in every language, and the
// words the Rust crate says it in.

import { Refusal, onLine } from '@nightworksio/lunarlight-lines';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why the HTML reader reads a page no further, by the names of the Rust crate's `Kind`: `syntax`
 * where the page ends inside a tag, which a browser drops with every byte after its `<`, and
 * `too_deep` where its elements nest deeper than the reader's depth.
 */
export type Kind = 'syntax' | 'too_deep';

/** What each kind says of the limit it passed, as the Rust crate says it. */
const SAID: Readonly<Record<Kind, (most: number) => Message>> = {
    syntax: () => messages.kindSyntax(),
    too_deep: (most) => messages.kindTooDeep(most),
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = ['syntax', 'too_deep'];

/** What `kind` says of `limit`. */
export function kindSays(kind: Kind, most = 0): string {
    return SAID[kind](most).english;
}

/**
 * Why a page was read no further, and where: `line 3: the markup is not written as XML writes it`,
 * a line ending at `\n` or `\r\n` alone, as the Rust crate counts lines. `at` is the byte of the
 * page's UTF-8 the tag at fault starts at. It holds nothing of the page, which may hold anything
 * its author wrote.
 */
export class XmlError extends Refusal<Kind> implements Says {
    override readonly name = 'XmlError';
    /** The deepest the reader reads, for `too_deep`, and 0 for `syntax`. */
    readonly most: number;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(kind: Kind, bytes: Uint8Array, at: number, most = 0) {
        const fault = SAID[kind](most);
        super(kind, fault.english, bytes, at, 'newline');
        this.most = most;
        this.said = onLine(this.line, fault).said;
    }
}
