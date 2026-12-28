// Why bytes are not one CBOR item in CTAP2's canonical form, by the name each reason has in every
// language, and the words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why bytes are not one CBOR item in CTAP2's canonical form. */
export type Reason =
    | 'too_long'
    | 'truncated'
    | 'reserved'
    | 'indefinite'
    | 'not_minimal'
    | 'tag'
    | 'float'
    | 'simple'
    | 'utf8'
    | 'depth'
    | 'items'
    | 'unsorted'
    | 'duplicate_key'
    | 'trailing';

/** What each reason says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    too_long: messages.tooLong,
    truncated: messages.truncated,
    reserved: messages.reserved,
    indefinite: messages.indefinite,
    not_minimal: messages.notMinimal,
    tag: messages.tag,
    float: messages.float,
    simple: messages.simple,
    utf8: messages.utf8,
    depth: messages.depth,
    items: messages.items,
    unsorted: messages.unsorted,
    duplicate_key: messages.duplicateKey,
    trailing: messages.trailing,
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = (Object.keys(SAID) as Reason[]).map(
    (kind) => [kind, SAID[kind]().english],
);

/**
 * Why bytes are not one CBOR item in CTAP2's canonical form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
export class CborError extends Error implements Says {
    override readonly name = 'CborError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * The byte the fault is at: the first of the item at fault, or, for bytes that end inside an
     * item's items, where the next was to begin, and for `trailing` the first after the item. Bytes
     * refused before they are read, `too_long`, name none.
     */
    readonly at: number | undefined;

    /** @internal */
    constructor(kind: Reason, at?: number) {
        const what = SAID[kind]();
        const message = at === undefined ? what : messages.at(what, at);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.at = at;
    }
}
