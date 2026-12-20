/**
 * The bytes of a structure, read from the front, big-endian, each read refused where too few are
 * left. A refusal is the caller's own: `refused` throws it, as its error names the structure.
 */
export declare class ByteReader {
    #private;
    /** A reader of `bytes`, which refuses through `refused`. */
    constructor(bytes: Uint8Array<ArrayBuffer>, refused: () => never);
    /**
     * The next `length` bytes. A length that is not a whole number of at least zero is refused as
     * one too long: no structure holds it, as the crate's `usize` holds none, and `subarray` would
     * read a negative one from the end and cut a fraction down.
     */
    take(length: number): Uint8Array<ArrayBuffer>;
    /** The next byte. */
    byte(): number;
    /** The next two bytes, as a number. */
    u16(): number;
    /** The next four bytes, as a number. */
    u32(): number;
    /** The next eight bytes, as a number, held whole in a `bigint` as a double does not hold it. */
    u64(): bigint;
    /**
     * The bytes of a field one byte counts, as a coded body's key id is written: one byte of
     * length, then that many. Where they are not all left, not even the length is taken.
     */
    countedU8(): Uint8Array<ArrayBuffer>;
    /**
     * The bytes of a field two bytes count, as a TPM writes a sized buffer (`TPM2B_`) and the
     * authenticator data a credential's id: two bytes of length, big-endian, then that many.
     * Where they are not all left, not even the length is taken.
     */
    countedU16(): Uint8Array<ArrayBuffer>;
    /** The bytes not read yet, which are left where they are. */
    left(): Uint8Array<ArrayBuffer>;
    /** Refuses where a byte is left: nothing may follow a structure. */
    end(): void;
    /** Refuses the structure, for a check of what was read. */
    refuse(): never;
}
