// Why bytes are not one CBOR item in deterministic form, by the name each kind has in every
// language, and the words the Rust crate says it in.

import { KindedError, type Message, joined, kindsOf, saysOf } from '@nightworksio/lunarlight-said';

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

/** The kinds that are a limit: the bytes, the depth or the items read. */
type Limit = 'too_long' | 'depth' | 'items';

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

/** What each kind that is a limit says, with the limit that was passed. */
const WITHIN: Readonly<Record<Limit, (what: Message, most: number) => Message>> = {
    too_long: messages.partBytes,
    depth: messages.partLevels,
    items: messages.partItems,
};

/** Every kind, in the order the Rust crate declares them. */
export const KINDS: readonly Kind[] = kindsOf(SAID);

/** What `kind` says, without where and without the limit that was passed. */
export const says: (kind: Kind) => string = saysOf(SAID);

/**
 * Why bytes are not one CBOR item in deterministic form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
export class CborError extends KindedError<Kind> {
    override readonly name = 'CborError';
    /**
     * The byte the fault is at: the first of the item at fault, or, for bytes that end inside an
     * item's items, where the next was to begin, and for `trailing` the first after the item. Bytes
     * refused before they are read, `too_long`, name none.
     */
    readonly at: number | undefined;
    /** The limit the bytes passed, for a kind that is one: in bytes, in levels or in items. */
    readonly most: number | undefined;

    /** @internal */
    constructor(kind: Exclude<Kind, Limit>, at: number);
    /** @internal */
    constructor(kind: Limit, at: number | undefined, most: number);
    constructor(kind: Kind, at: number | undefined, most?: number) {
        const fault = SAID[kind]();
        const what = most === undefined ? fault : WITHIN[kind as Limit](fault, most);
        super(kind, at === undefined ? what : joined.atByte(what, at));
        this.at = at;
        this.most = most;
    }
}
