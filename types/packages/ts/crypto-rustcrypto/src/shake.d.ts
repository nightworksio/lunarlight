/**
 * SHAKE128 or SHAKE256: the bytes handed to {@link Shake.absorb}, then as many bytes of output as
 * {@link Shake.squeeze} is asked for, each call going on where the one before stopped. Nothing is
 * absorbed once output has been squeezed, which is all ML-DSA asks of it.
 */
export declare class Shake {
    #private;
    /** A SHAKE of `strength` bits of security: 128 or 256. */
    constructor(strength: 128 | 256);
    /** Adds `bytes` after those before them, and answers this SHAKE for the next. */
    absorb(bytes: Uint8Array): this;
    /** The next `length` bytes of output. */
    squeeze(length: number): Uint8Array;
}
/** The first `length` bytes SHAKE256 makes of `parts`, absorbed one after another. */
export declare function shake256(length: number, ...parts: readonly Uint8Array[]): Uint8Array;
