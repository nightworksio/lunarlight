// Why bytes are not one CBOR item in CTAP2's canonical form, by the name each reason has in every
// language, and the words the Rust crate says it in.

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
const SAYS: Readonly<Record<Reason, string>> = {
    too_long: 'the CBOR is longer than is read',
    truncated: 'the CBOR ends inside an item',
    reserved: "a head's additional information is one RFC 8949 reserves",
    indefinite: "an item's length is not given before it",
    not_minimal: "a head's number is not written in its fewest bytes",
    tag: 'an item is tagged',
    float: 'an item is a floating-point number',
    simple: 'an item is a simple value other than false, true and null',
    utf8: 'a text is not UTF-8',
    depth: 'a map or an array is nested deeper than is read',
    items: 'the CBOR holds more items than are read',
    unsorted: "a map's key is written before the key it follows",
    duplicate_key: "a map's key is written twice",
    trailing: 'something follows the item',
};

/** Every reason, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Reason, string])[] = Object.entries(SAYS) as [
    Reason,
    string,
][];

/**
 * Why bytes are not one CBOR item in CTAP2's canonical form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
export class CborError extends Error {
    override readonly name = 'CborError';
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
        super(at === undefined ? SAYS[kind] : `${SAYS[kind]}, at byte ${String(at)}`);
        this.kind = kind;
        this.at = at;
    }
}
