// SHA-256 (FIPS 180-4), for what is worked out at once: the challenge of a PKCE verifier, the
// fingerprint of a finding. The digest of the platform, `crypto.subtle.digest`, is waited for, so
// the few lines of the algorithm are here instead.

import type { Bytes } from './text.ts';
import { turned32 } from './words.ts';

/** The first 32 bits of the fractional parts of the cube roots of the first 64 primes. */
const K = Uint32Array.from([
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

/** The eight words a hash is worked out in. */
type Words = [number, number, number, number, number, number, number, number];

/** The words a hash starts from: the first 32 bits of the fractional parts of the square roots of the first 8 primes. */
const INITIAL = Uint32Array.from([
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
]);

/** The SHA-256 of `bytes`, its 32 bytes, in memory of their own, as WebCrypto takes them. */
export function sha256(bytes: Uint8Array): Bytes {
    return new Sha256().update(bytes).digest();
}

/**
 * A SHA-256 taken as its bytes come: each whole block is worked into the hash as it is handed over,
 * and only the block not yet whole is kept, so a digest of many parts is taken in time and memory
 * that do not grow with how often it is asked for. {@link Sha256.digest} leaves it as it was, and
 * more bytes may follow.
 */
export class Sha256 {
    /** The hash so far, of every whole block handed over, as big-endian words. */
    readonly #hash = new DataView(new ArrayBuffer(32));
    /** The bytes of the block not yet whole. */
    readonly #block = new Uint8Array(64);
    #filled = 0;
    /** How many bytes were handed over. */
    #length = 0;

    constructor() {
        INITIAL.forEach((word, at) => {
            this.#hash.setUint32(at * 4, word);
        });
    }

    /** Adds `bytes` after those before them, and answers this hash for the next. */
    update(bytes: Uint8Array): this {
        this.#length += bytes.length;
        let at = 0;
        if (this.#filled > 0) {
            at = Math.min(64 - this.#filled, bytes.length);
            this.#block.set(bytes.subarray(0, at), this.#filled);
            this.#filled += at;
            if (this.#filled < 64) {
                return this;
            }
            compress(this.#hash, this.#block, 0);
            this.#filled = 0;
        }
        for (; at + 64 <= bytes.length; at += 64) {
            compress(this.#hash, bytes, at);
        }
        this.#block.set(bytes.subarray(at));
        this.#filled = bytes.length - at;
        return this;
    }

    /** The SHA-256 of every byte handed over, its 32 bytes, in memory of their own. */
    digest(): Bytes {
        // The bytes not yet whole, a 1 bit, zeros to 56 bytes past a block, and the length in bits.
        const tail = new Uint8Array(this.#filled + 9 > 64 ? 128 : 64);
        tail.set(this.#block.subarray(0, this.#filled));
        tail[this.#filled] = 0x80;
        const view = new DataView(tail.buffer);
        view.setUint32(tail.length - 8, Math.floor(this.#length / 0x20_00_00_00));
        view.setUint32(tail.length - 4, (this.#length * 8) >>> 0);
        const digest = new Uint8Array(this.#hash.buffer.slice(0));
        const hash = new DataView(digest.buffer);
        for (let block = 0; block < tail.length; block += 64) {
            compress(hash, tail, block);
        }
        return digest;
    }
}

/**
 * The message schedule, held as big-endian words: one for every block, which is worked out whole
 * before the next one starts.
 */
const SCHEDULE = new DataView(new ArrayBuffer(64 * 4));

/**
 * The block of `bytes` at `block` worked into `hash`, every word written taken modulo 2^32. Each
 * turn right by `n` bits FIPS 180-4 writes, ROTR^n, is a turn left by `32 - n`.
 */
function compress(hash: DataView, bytes: Uint8Array, block: number): void {
    const view = new DataView(bytes.buffer, bytes.byteOffset + block, 64);
    const w = SCHEDULE;
    const word = (t: number): number => w.getUint32(t * 4);
    for (let t = 0; t < 64; t++) {
        if (t < 16) {
            w.setUint32(t * 4, view.getUint32(t * 4));
        } else {
            const [early, late] = [word(t - 15), word(t - 2)];
            const s0 = turned32(early, 32 - 7) ^ turned32(early, 32 - 18) ^ (early >>> 3);
            const s1 = turned32(late, 32 - 17) ^ turned32(late, 32 - 19) ^ (late >>> 10);
            w.setUint32(t * 4, word(t - 16) + s0 + word(t - 7) + s1);
        }
    }
    let [a, b, c, d, e, f, g, h] = Array.from({ length: 8 }, (_, at) =>
        hash.getUint32(at * 4),
    ) as Words;
    for (const [t, k] of K.entries()) {
        const s1 = turned32(e, 32 - 6) ^ turned32(e, 32 - 11) ^ turned32(e, 32 - 25);
        const choice = (e & f) ^ (~e & g);
        const first = (h + s1 + choice + k + word(t)) >>> 0;
        const s0 = turned32(a, 32 - 2) ^ turned32(a, 32 - 13) ^ turned32(a, 32 - 22);
        const majority = (a & b) ^ (a & c) ^ (b & c);
        [h, g, f, e, d, c, b, a] = [
            g,
            f,
            e,
            (d + first) >>> 0,
            c,
            b,
            a,
            (first + s0 + majority) >>> 0,
        ];
    }
    [a, b, c, d, e, f, g, h].forEach((added, at) => {
        hash.setUint32(at * 4, hash.getUint32(at * 4) + added);
    });
}

/** `bytes` as hexadecimal digits in lower case, two to a byte, as a digest is written. */
export function hex(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}
