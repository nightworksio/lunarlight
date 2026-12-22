/** Why a text is not a size. */
export type Reason = 'empty' | 'too_long' | 'number' | 'places' | 'partial_byte' | 'unit' | 'ambiguous' | 'too_large';
/** Every reason, in the order the Rust crate declares them, with what it says. */
export declare const KINDS: readonly (readonly [Reason, string])[];
/**
 * Why a text is not a size: the kind of fault and nothing else, so it may be printed wherever the
 * text may not.
 */
export declare class UnitsError extends Error {
    readonly name = "UnitsError";
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /**
     * Where a unit there is not is a slip of a symbol, as `MBB` is of `MB`, that symbol. It is one of
     * the units' own symbols, so the error still holds nothing of the text.
     */
    readonly meant: string | undefined;
    /** @internal */
    constructor(kind: Reason, meant?: string);
}
/** What follows the words of `unit` where it names the symbol the unit most likely meant. */
export declare function meantSays(meant: string): string;
