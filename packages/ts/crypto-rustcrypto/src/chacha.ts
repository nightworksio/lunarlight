// ChaCha20-Poly1305 as RFC 8439 writes it (section 2.8), which WebCrypto does not carry, so a value
// sealed with it here is the one the Rust adapter seals. Every step works on fixed-width words,
// with no branch and no index on a byte of the key or the text, and the tag is compared in full.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

/** The bytes of a key, of a nonce and of a tag. */
const KEY = 32;
const NONCE = 12;
const TAG = 16;

/** The bytes of one block of ChaCha20 and of Poly1305. */
const BLOCK = 64;
const CHUNK = 16;

/** "expand 32-byte k", the first four words of every block (section 2.3). */
const SIGMA = [0x61707865, 0x3320646e, 0x79622d32, 0x6b206574];

/** Poly1305's limbs: ten of 13 bits are its 130, and 2^130 is 5 modulo its prime. */
const LIMBS = 10;
const LIMB = 0x2000;
const WRAP = 5;

/** `word` turned left by `by` bits. */
function turned(word: number, by: number): number {
    return ((word << by) | (word >>> (32 - by))) >>> 0;
}

/** The little-endian word at `at` of `bytes`. */
function wordAt(bytes: Bytes, at: number): number {
    return (
        ((bytes[at] ?? 0) |
            ((bytes[at + 1] ?? 0) << 8) |
            ((bytes[at + 2] ?? 0) << 16) |
            ((bytes[at + 3] ?? 0) << 24)) >>>
        0
    );
}

/** The quarter round of section 2.1 on the words `a`, `b`, `c` and `d` of `x`. */
function quarter(x: Uint32Array, a: number, b: number, c: number, d: number): void {
    const at = (index: number): number => x[index] ?? 0;
    x[a] = at(a) + at(b);
    x[d] = turned(at(d) ^ at(a), 16);
    x[c] = at(c) + at(d);
    x[b] = turned(at(b) ^ at(c), 12);
    x[a] = at(a) + at(b);
    x[d] = turned(at(d) ^ at(a), 8);
    x[c] = at(c) + at(d);
    x[b] = turned(at(b) ^ at(c), 7);
}

/** The block of key stream at `counter` under `key` and `nonce` (section 2.3). */
function block(key: Bytes, counter: number, nonce: Bytes): Bytes {
    const state = new Uint32Array(16);
    state.set(SIGMA);
    for (let word = 0; word < 8; word += 1) {
        state[4 + word] = wordAt(key, word * 4);
    }
    state[12] = counter;
    for (let word = 0; word < 3; word += 1) {
        state[13 + word] = wordAt(nonce, word * 4);
    }
    const x = state.slice();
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
    const out = new Uint8Array(BLOCK);
    const view = new DataView(out.buffer);
    for (let word = 0; word < 16; word += 1) {
        view.setUint32(word * 4, ((x[word] ?? 0) + (state[word] ?? 0)) >>> 0, true);
    }
    x.fill(0);
    state.fill(0);
    return out;
}

/** `text` under the key stream from block `first` on, under `key` and `nonce` (section 2.4). */
export function chacha20(key: Bytes, first: number, nonce: Bytes, text: Bytes): Bytes {
    const out = new Uint8Array(text.length);
    for (let at = 0; at < text.length; at += BLOCK) {
        const stream = block(key, (first + at / BLOCK) >>> 0, nonce);
        for (let byte = 0; byte < BLOCK && at + byte < text.length; byte += 1) {
            out[at + byte] = (text[at + byte] ?? 0) ^ (stream[byte] ?? 0);
        }
        stream.fill(0);
    }
    return out;
}

/** The 130 bits at the start of `bytes` as ten limbs of 13 bits, a byte past its end as 0. */
function limbs(bytes: Bytes): number[] {
    const out: number[] = [];
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const bit = limb * 13;
        const at = bit >>> 3;
        const held = (bytes[at] ?? 0) | ((bytes[at + 1] ?? 0) << 8) | ((bytes[at + 2] ?? 0) << 16);
        out.push((held >>> (bit & 7)) & (LIMB - 1));
    }
    return out;
}

/**
 * `h` with each limb carried into the next, below 2^13, and what passes the last limb carried
 * into the first five times over, since 2^130 is 5 modulo the prime. The sums are below 2^53, so
 * each is exact as a number.
 */
function carried(h: number[]): void {
    let carry = 0;
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const sum = (h[limb] ?? 0) + carry;
        carry = Math.floor(sum / LIMB);
        h[limb] = sum - carry * LIMB;
    }
    const first = (h[0] ?? 0) + carry * WRAP;
    carry = Math.floor(first / LIMB);
    h[0] = first - carry * LIMB;
    h[1] = (h[1] ?? 0) + carry;
}

/** `h` times `r`, modulo 2^130 − 5, but for a last carry. */
function multiplied(h: readonly number[], r: readonly number[]): number[] {
    const product: number[] = [];
    for (let at = 0; at < LIMBS; at += 1) {
        let sum = 0;
        for (let limb = 0; limb < LIMBS; limb += 1) {
            // A limb past the last stands 2^130 higher, which is 5 times as much.
            const other = limb <= at ? (r[at - limb] ?? 0) : (r[at + LIMBS - limb] ?? 0) * WRAP;
            sum += (h[limb] ?? 0) * other;
        }
        product.push(sum);
    }
    carried(product);
    return product;
}

/** The Poly1305 tag of `message` under the one-time key `key` (section 2.5). */
export function poly1305(key: Bytes, message: Bytes): Bytes {
    // r is clamped as section 2.5.1 has it.
    const clamped = key.slice(0, CHUNK);
    for (const at of [3, 7, 11, 15]) {
        clamped[at] = (clamped[at] ?? 0) & 0x0f;
    }
    for (const at of [4, 8, 12]) {
        clamped[at] = (clamped[at] ?? 0) & 0xfc;
    }
    const r = limbs(clamped);
    clamped.fill(0);
    let h = new Array<number>(LIMBS).fill(0);
    const chunk = new Uint8Array(CHUNK + 1);
    for (let at = 0; at < message.length; at += CHUNK) {
        chunk.fill(0);
        const part = message.subarray(at, at + CHUNK);
        chunk.set(part);
        chunk[part.length] = 1;
        const n = limbs(chunk);
        h = multiplied(h.map((limb, index) => limb + (n[index] ?? 0)), r);
    }
    chunk.fill(0);
    carried(h);
    carried(h);
    // h is below 2^130 and so below twice the prime: h + 5 − 2^130 is h less the prime, taken
    // where it is not negative, chosen by arithmetic rather than a branch.
    const less = h.slice();
    less[0] = (less[0] ?? 0) + WRAP;
    let carry = 0;
    for (let limb = 0; limb < LIMBS; limb += 1) {
        const sum = (less[limb] ?? 0) + carry;
        carry = Math.floor(sum / LIMB);
        less[limb] = sum - carry * LIMB;
    }
    const reduced = h.map((limb, index) => limb * (1 - carry) + (less[index] ?? 0) * carry);
    // The low 128 bits, and s added to them modulo 2^128.
    const tag = new Uint8Array(TAG);
    let held = 0;
    let bits = 0;
    let written = 0;
    for (const limb of reduced) {
        held |= limb << bits;
        bits += 13;
        while (bits >= 8 && written < TAG) {
            tag[written] = held & 0xff;
            held >>>= 8;
            bits -= 8;
            written += 1;
        }
    }
    let sum = 0;
    for (let at = 0; at < TAG; at += 1) {
        sum = (tag[at] ?? 0) + (key[CHUNK + at] ?? 0) + (sum >>> 8);
        tag[at] = sum & 0xff;
    }
    return tag;
}

/** `length` as the eight little-endian bytes section 2.8 writes it in. */
function length64(length: number): Bytes {
    const out = new Uint8Array(8);
    const view = new DataView(out.buffer);
    view.setUint32(0, length >>> 0, true);
    view.setUint32(4, Math.floor(length / 0x1_0000_0000), true);
    return out;
}

/** The tag of `sealed` bound to `bound` under `key` and `nonce` (section 2.8). */
function tagOf(key: Bytes, nonce: Bytes, bound: Bytes, sealed: Bytes): Bytes {
    const oneTime = block(key, 0, nonce).subarray(0, KEY);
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
    const tag = poly1305(oneTime, data);
    oneTime.fill(0);
    return tag;
}

/** `plain` sealed under `key` with `nonce`, bound to `bound`: the ciphertext and then the tag. */
export function chacha20Poly1305Sealed(
    key: Bytes,
    nonce: Bytes,
    bound: Bytes,
    plain: Bytes,
): Bytes {
    if (key.length !== KEY || nonce.length !== NONCE) {
        throw new RangeError('ChaCha20-Poly1305 takes a key of 32 bytes and a nonce of 12');
    }
    const sealed = chacha20(key, 1, nonce, plain);
    const out = new Uint8Array(sealed.length + TAG);
    out.set(sealed);
    out.set(tagOf(key, nonce, bound, sealed), sealed.length);
    return out;
}

/**
 * What `sealed`, the ciphertext and then the tag, holds under `key` with `nonce`, bound to
 * `bound`; nothing where its tag does not hold, which is compared in full before anything is
 * deciphered.
 */
export function chacha20Poly1305Opened(
    key: Bytes,
    nonce: Bytes,
    bound: Bytes,
    sealed: Bytes,
): Bytes | undefined {
    if (key.length !== KEY || nonce.length !== NONCE || sealed.length < TAG) {
        return undefined;
    }
    const text = sealed.subarray(0, sealed.length - TAG);
    const expected = tagOf(key, nonce, bound, text);
    const given = sealed.subarray(sealed.length - TAG);
    let differs = 0;
    for (let at = 0; at < TAG; at += 1) {
        differs |= (expected[at] ?? 0) ^ (given[at] ?? 0);
    }
    return differs === 0 ? chacha20(key, 1, nonce, text) : undefined;
}
