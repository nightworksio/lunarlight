// Bytes read from the front, big-endian, as the Rust crate `lunarlight-bytes` reads a binary
// structure: each read takes what it names or refuses and takes nothing, so that a structure cut
// short is refused by the read that runs out, and by nothing else.

/**
 * The bytes of a structure, read from the front, big-endian, each read refused where too few are
 * left. A refusal is the caller's own: `refused` throws it, as its error names the structure.
 */
export class ByteReader {
    #rest: Uint8Array<ArrayBuffer>;
    readonly #refused: () => never;

    /** A reader of `bytes`, which refuses through `refused`. */
    constructor(bytes: Uint8Array<ArrayBuffer>, refused: () => never) {
        this.#rest = bytes;
        this.#refused = refused;
    }

    /**
     * The next `length` bytes. A length that is not a whole number of at least zero is refused as
     * one too long: no structure holds it, as the crate's `usize` holds none, and `subarray` would
     * read a negative one from the end and cut a fraction down.
     */
    take(length: number): Uint8Array<ArrayBuffer> {
        if (!Number.isInteger(length) || length < 0 || length > this.#rest.length) {
            return this.refuse();
        }
        const taken = this.#rest.subarray(0, length);
        this.#rest = this.#rest.subarray(length);
        return taken;
    }

    /** The next byte. */
    byte(): number {
        return this.#view(1).getUint8(0);
    }

    /** The next two bytes, as a number. */
    u16(): number {
        return this.#view(2).getUint16(0);
    }

    /** The next four bytes, as a number. */
    u32(): number {
        return this.#view(4).getUint32(0);
    }

    /** The next eight bytes, as a number, held whole in a `bigint` as a double does not hold it. */
    u64(): bigint {
        return this.#view(8).getBigUint64(0);
    }

    /**
     * The bytes of a field one byte counts, as a coded body's key id is written: one byte of
     * length, then that many. Where they are not all left, not even the length is taken.
     */
    countedU8(): Uint8Array<ArrayBuffer> {
        return this.#counted(1, this.#rest[0] ?? this.refuse());
    }

    /**
     * The bytes of a field two bytes count, as a TPM writes a sized buffer (`TPM2B_`) and the
     * authenticator data a credential's id: two bytes of length, big-endian, then that many.
     * Where they are not all left, not even the length is taken.
     */
    countedU16(): Uint8Array<ArrayBuffer> {
        if (this.#rest.length < 2) {
            return this.refuse();
        }
        return this.#counted(
            2,
            new DataView(this.#rest.buffer, this.#rest.byteOffset).getUint16(0),
        );
    }

    /** The bytes not read yet, which are left where they are. */
    left(): Uint8Array<ArrayBuffer> {
        return this.#rest;
    }

    /** Refuses where a byte is left: nothing may follow a structure. */
    end(): void {
        if (this.#rest.length > 0) {
            this.refuse();
        }
    }

    /** Refuses the structure, for a check of what was read. */
    refuse(): never {
        return this.#refused();
    }

    /** The `length` bytes after a field's length of `counted` bytes: both are taken, or neither. */
    #counted(counted: number, length: number): Uint8Array<ArrayBuffer> {
        if (counted + length > this.#rest.length) {
            return this.refuse();
        }
        this.#rest = this.#rest.subarray(counted);
        return this.take(length);
    }

    /** The next `length` bytes, to read a number of them. */
    #view(length: number): DataView {
        const bytes = this.take(length);
        return new DataView(bytes.buffer, bytes.byteOffset, length);
    }
}
