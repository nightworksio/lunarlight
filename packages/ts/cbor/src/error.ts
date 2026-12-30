// Why bytes are not one CBOR item in deterministic form, by the name each kind has in every
// language, and the words the Rust crate says it in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** Why bytes are not one CBOR item in deterministic form. */
export type Kind =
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

/** What each kind says, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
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

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = Object.keys(SAID) as Kind[];

/** What `kind` says, without where. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/**
 * Why bytes are not one CBOR item in deterministic form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
export class CborError extends Error implements Says {
    override readonly name = 'CborError';
    /** What it says, in no language. */
    readonly said: Said;
    /** The kind's name, the same in every language. */
    readonly kind: Kind;
    /**
     * The byte the fault is at: the first of the item at fault, or, for bytes that end inside an
     * item's items, where the next was to begin, and for `trailing` the first after the item. Bytes
     * refused before they are read, `too_long`, name none.
     */
    readonly at: number | undefined;

    /** @internal */
    constructor(kind: Kind, at?: number) {
        const what = SAID[kind]();
        const message = at === undefined ? what : messages.at(what, at);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.at = at;
    }
}
