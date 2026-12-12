// Bytes read from the front, big-endian, as the Rust crates read a binary structure with
// `split_at_checked`: each read takes what it names or refuses, so that a structure cut short is
// refused by the read that runs out, and by nothing else.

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

    /** The next `length` bytes. */
    take(length: number): Uint8Array<ArrayBuffer> {
        if (length > this.#rest.length) {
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

    /**
     * The bytes of a sized buffer, as a TPM writes one (`TPM2B_`) and the authenticator data a
     * credential's id: two bytes of length, then that many.
     */
    sized(): Uint8Array<ArrayBuffer> {
        return this.take(this.u16());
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

    /** The next `length` bytes, to read a number of them. */
    #view(length: number): DataView {
        const bytes = this.take(length);
        return new DataView(bytes.buffer, bytes.byteOffset, length);
    }
}
