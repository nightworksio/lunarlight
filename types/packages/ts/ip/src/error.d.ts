/** Why a text is not an address or a range. */
export type Reason = 'empty' | 'too_long' | 'zone' | 'address' | 'prefix' | 'host_bits';
/** Every reason, in the order the Rust crate declares them, with what it says. */
export declare const KINDS: readonly (readonly [Reason, string])[];
/** What `reason` says. */
export declare function says(reason: Reason): string;
/**
 * Why a text is not an address or a range: the kind of fault and nothing else, so it may be
 * printed wherever the text may not.
 */
export declare class IpError extends Error {
    readonly name = "IpError";
    /** The reason's name, the same in every language. */
    readonly kind: Reason;
    /** @internal */
    constructor(kind: Reason);
}
