/** Why bytes are not one CBOR item in CTAP2's canonical form. */
export type Reason = 'too_long' | 'truncated' | 'reserved' | 'indefinite' | 'not_minimal' | 'tag' | 'float' | 'simple' | 'utf8' | 'depth' | 'items' | 'unsorted' | 'duplicate_key' | 'trailing';
/** Every reason, in the order the Rust crate declares them, with what it says. */
export declare const KINDS: readonly (readonly [Reason, string])[];
/**
 * Why bytes are not one CBOR item in CTAP2's canonical form, and the byte, counted from 0, the
 * fault is at. It holds nothing of the bytes, so it may be printed wherever they may not.
 */
export declare class CborError extends Error {
    readonly name = "CborError";
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * The byte the fault is at: the first of the item at fault, or, for bytes that end inside an
     * item's items, where the next was to begin, and for `trailing` the first after the item. Bytes
     * refused before they are read, `too_long`, name none.
     */
    readonly at: number | undefined;
    /** @internal */
    constructor(kind: Reason, at?: number);
}
