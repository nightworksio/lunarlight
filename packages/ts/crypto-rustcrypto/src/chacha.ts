// ChaCha20-Poly1305 as RFC 8439 writes it (section 2.8), which WebCrypto does not carry, so a value
// sealed with it here is the one the Rust adapter seals. Every step works on fixed-width words,
// with no branch and no index on a byte of the key or the text, and the tag is compared in full.

import { type Bytes, turned32 } from '@nightworksio/lunarlight-shared';

/** The bytes of a key and of a tag. */
const KEY = 32;
const TAG = 16;

/** The bytes of one block of ChaCha20 and of Poly1305. */
const BLOCK = 64;
const CHUNK = 16;

/** "expand 32-byte k", the first four words of every block (section 2.3). */
const SIGMA = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574];

/** Poly1305's limbs: ten of 13 bits are its 130, and 2^130 is 5 modulo its prime. */
const LIMBS = 10;
const BITS = 13;
const LIMB = 2 ** BITS;
const WRAP = 5;

/** `bytes` read as a `DataView`, which reads a byte or a word at any place as a number. */
function viewOf(bytes: Bytes): DataView {
    return new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

/** The quarter round of section 2.1 on the words `a`, `b`, `c` and `d` of `x`, little-endian. */
function quarter(x: DataView, a: number, b: number, c: number, d: number): void {
    const at = (index: number): number => x.getUint32(index * 4, true);
    // A word written is taken modulo 2^32, as `setUint32` writes any number.
    const set = (index: number, value: number): void => {
        x.setUint32(index * 4, value, true);
    };
    set(a, at(a) + at(b));
    set(d, turned32(at(d) ^ at(a), 16));
    set(c, at(c) + at(d));
    set(b, turned32(at(b) ^ at(c), 12));
    set(a, at(a) + at(b));
    set(d, turned32(at(d) ^ at(a), 8));
    set(c, at(c) + at(d));
    set(b, turned32(at(b) ^ at(c), 7));
}

/** The block of key stream at `counter` under `key` and `nonce` (section 2.3). */
function block(key: Bytes, counter: number, nonce: Bytes): Bytes {
    const initial = new Uint8Array(BLOCK);
    const state = viewOf(initial);
    SIGMA.forEach((word, at) => {
        state.setUint32(at * 4, word, true);
    });
    initial.set(key, 16);
    state.setUint32(48, counter, true);
    initial.set(nonce, 52);
    const out = initial.slice();
    const x = viewOf(out);
    for (let round = 0; round < 10; round += 1) {
        quarter(x, 0, 4, 8, 12);
        quarter(x, 1, 5, 9, 13);
        quarter(x, 2, 6, 10, 14);
        quarter(x, 3, 7, 11, 15);
        quarter(x, 0, 5, 10, 15);
        quarter(x, 1, 6, 11, 12);
        quarter(x, 2, 7, 8, 13);
        quarter(x, 3, 4, 9, 14);
    }
    for (let word = 0; word < 16; word += 1) {
        x.setUint32(word * 4, x.getUint32(word * 4, true) + state.getUint32(word * 4, true), true);
    }
    initial.fill(0);
    return out;
}

/**
 * `text` under the key stream from block `first` on, under `key` and `nonce` (section 2.4). Each
 * block is drawn at the first byte it covers, and wiped once the next is drawn and at the end.
 */
export function chacha20(key: Bytes, first: number, nonce: Bytes, text: Bytes): Bytes {
    const out = new Uint8Array(text.length);
    let counter = first;
    let stream = new Uint8Array(BLOCK);
    // One view a block, not one a byte.
    let view = viewOf(stream);
    text.forEach((byte, at) => {
        const on = at % BLOCK;
        if (on === 0) {
            stream.fill(0);
            stream = block(key, counter, nonce);
            view = viewOf(stream);
            counter = (counter + 1) >>> 0;
        }
        out[at] = byte ^ view.getUint8(on);
    });
    stream.fill(0);
    return out;
}

/**
 * Poly1305's ten limbs of 13 bits, each a whole number held exactly in a double, read and written
 * by its place.
 */
class Limbs {
    readonly #bytes = new Uint8Array(LIMBS * 8);
    readonly #view = viewOf(this.#bytes);

    /** The limb at `limb`. */
    at(limb: number): number {
        return this.#view.getFloat64(limb * 8);
    }

    /** The limb at `limb`, set to `value`. */
    set(limb: number, value: number): void {
        this.#view.setFloat64(limb * 8, value);
    }

    /** The same limbs, held apart. */
    copied(): Limbs {
        const copy = new Limbs();
        copy.#bytes.set(this.#bytes);
        return copy;
    }

    /** Every limb set to 0, so that nothing of a key or a tag is left. */
    wipe(): void {
        this.#bytes.fill(0);
    }
}

/** The 130 bits at the start of `bytes` as ten limbs of 13 bits, a byte past its end as 0. */
function limbs(bytes: Bytes): Limbs {
    // Two bytes more than the 130 bits reach, so that the last limb's three bytes are all read.
    const padded = new Uint8Array(CHUNK + 3);
    padded.set(bytes.subarray(0, CHUNK + 1));
    const view = viewOf(padded);
    const out = new Limbs();
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const bit = limb * BITS;
        const at = bit >>> 3;
        const held =
            view.getUint8(at) | (view.getUint8(at + 1) << 8) | (view.getUint8(at + 2) << 16);
        out.set(limb, (held >>> (bit & 7)) & (LIMB - 1));
    }
    padded.fill(0);
    return out;
}

/**
 * `h` with each limb carried into the next, below 2^13, and what passes the last limb carried
 * into the first five times over, since 2^130 is 5 modulo the prime. The sums are below 2^53, so
 * each is exact as a number.
 */
function carried(h: Limbs): void {
    let carry = 0;
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const sum = h.at(limb) + carry;
        carry = Math.floor(sum / LIMB);
        h.set(limb, sum - carry * LIMB);
    }
    const first = h.at(0) + carry * WRAP;
    carry = Math.floor(first / LIMB);
    h.set(0, first - carry * LIMB);
    h.set(1, h.at(1) + carry);
}

/** `h` times `r`, modulo 2^130 − 5, but for a last carry. */
function multiplied(h: Limbs, r: Limbs): Limbs {
    const product = new Limbs();
    for (let at = 0; at < LIMBS; at += 1) {
        let sum = 0;
        for (let limb = 0; limb < LIMBS; limb += 1) {
            // A limb past the last stands 2^130 higher, which is 5 times as much.
            const other = limb <= at ? r.at(at - limb) : r.at(at + LIMBS - limb) * WRAP;
            sum += h.at(limb) * other;
        }
        product.set(at, sum);
    }
    carried(product);
    return product;
}

/** The Poly1305 tag of `message` under the one-time key `key` (section 2.5). */
export function poly1305(key: Bytes, message: Bytes): Bytes {
    // r is clamped as section 2.5.1 has it.
    const clamped = key.slice(0, CHUNK);
    const clamping = viewOf(clamped);
    for (const at of [3, 7, 11, 15]) {
        clamping.setUint8(at, clamping.getUint8(at) & 0x0f);
    }
    for (const at of [4, 8, 12]) {
        clamping.setUint8(at, clamping.getUint8(at) & 0xfc);
    }
    const r = limbs(clamped);
    clamped.fill(0);
    let h = new Limbs();
    const chunk = new Uint8Array(CHUNK + 1);
    for (let at = 0; at < message.length; at += CHUNK) {
        chunk.fill(0);
        const part = message.subarray(at, at + CHUNK);
        chunk.set(part);
        chunk[part.length] = 1;
        const n = limbs(chunk);
        for (let limb = 0; limb < LIMBS; limb += 1) {
            h.set(limb, h.at(limb) + n.at(limb));
        }
        n.wipe();
        const next = multiplied(h, r);
        h.wipe();
        h = next;
    }
    chunk.fill(0);
    r.wipe();
    // The last product's carry leaves every limb below 2^13 but the second, which it may take
    // less than 2^11 past it; one more carry passes the last limb only by way of that one, so
    // what it leaves is below 2^13 throughout.
    carried(h);
    // h is below 2^130 and so below twice the prime: h + 5 − 2^130 is h less the prime, taken
    // where it is not negative, chosen by arithmetic rather than a branch.
    const less = h.copied();
    less.set(0, less.at(0) + WRAP);
    let carry = 0;
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const sum = less.at(limb) + carry;
        carry = Math.floor(sum / LIMB);
        less.set(limb, sum - carry * LIMB);
    }
    // The limb of h less the prime where that is not negative, else of h, and 0 past the last.
    const chosen = (limb: number): number =>
        limb < LIMBS ? h.at(limb) * (1 - carry) + less.at(limb) * carry : 0;
    // The low 128 bits, each byte from the limb it starts in and the next, and s added to them
    // modulo 2^128.
    const s = viewOf(key);
    let sum = 0;
    const tag = Uint8Array.from({ length: TAG }, (_, at) => {
        const bit = at * 8;
        const limb = Math.floor(bit / BITS);
        const pair = chosen(limb) + chosen(limb + 1) * LIMB;
        const byte = Math.floor(pair / 2 ** (bit % BITS)) & 0xff;
        sum = byte + s.getUint8(CHUNK + at) + (sum >>> 8);
        return sum & 0xff;
    });
    h.wipe();
    less.wipe();
    return tag;
}

/** `length` as the eight little-endian bytes section 2.8 writes it in. */
function length64(length: number): Bytes {
    const out = new Uint8Array(8);
    new DataView(out.buffer).setBigUint64(0, BigInt(length), true);
    return out;
}

/** The tag of `sealed` bound to `bound` under `key` and `nonce` (section 2.8). */
function tagOf(key: Bytes, nonce: Bytes, bound: Bytes, sealed: Bytes): Bytes {
    // The first block's first 32 bytes are the one-time key; all 64 are wiped once it is used.
    const first = block(key, 0, nonce);
    const padding = (length: number): number => (CHUNK - (length % CHUNK)) % CHUNK;
    const data = new Uint8Array(
        bound.length + padding(bound.length) + sealed.length + padding(sealed.length) + 16,
    );
    data.set(bound, 0);
    const at = bound.length + padding(bound.length);
    data.set(sealed, at);
    const lengths = at + sealed.length + padding(sealed.length);
    data.set(length64(bound.length), lengths);
    data.set(length64(sealed.length), lengths + 8);
    const tag = poly1305(first.subarray(0, KEY), data);
    first.fill(0);
    return tag;
}

/**
 * `plain` sealed under `key` with `nonce`, bound to `bound`: the ciphertext and then the tag. The key
 * is of 32 bytes and the nonce of 12, as the `Sealer` port hands them.
 */
export function chacha20Poly1305Sealed(
    key: Bytes,
    nonce: Bytes,
    bound: Bytes,
    plain: Bytes,
): Bytes {
    const sealed = chacha20(key, 1, nonce, plain);
    const out = new Uint8Array(sealed.length + TAG);
    out.set(sealed);
    out.set(tagOf(key, nonce, bound, sealed), sealed.length);
    return out;
}

/**
 * What `sealed`, the ciphertext and then the tag, holds under `key` with `nonce`, bound to
 * `bound`; nothing where its tag does not hold, which is compared in full before anything is
 * deciphered. The key is of 32 bytes, the nonce of 12 and `sealed` at least as long as a tag, as
 * the `Sealer` port hands them.
 */
export function chacha20Poly1305Opened(
    key: Bytes,
    nonce: Bytes,
    bound: Bytes,
    sealed: Bytes,
): Bytes | undefined {
    const text = sealed.subarray(0, sealed.length - TAG);
    const expected = tagOf(key, nonce, bound, text);
    const given = sealed.subarray(sealed.length - TAG);
    const told = viewOf(given);
    let differs = 0;
    expected.forEach((byte, at) => {
        differs |= byte ^ told.getUint8(at);
    });
    return differs === 0 ? chacha20(key, 1, nonce, text) : undefined;
}
