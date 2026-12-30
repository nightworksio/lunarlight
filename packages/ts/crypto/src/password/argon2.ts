// Argon2id (RFC 9106), version 0x13, and the BLAKE2b (RFC 7693) it hashes with, as the Rust crate
// makes a password's hash with them. No platform carries either, so the few lines are here.
//
// Both work on 64-bit words, which JavaScript has no fast arithmetic for, so each word is held as
// its two halves in a `DataView`, little-endian as both write their bytes, and every sum carries
// from the low half into the high one by hand. A word is named by its index in the view.

import { type Bytes, halves, joined, turned64 } from '@nightworksio/lunarlight-shared';

/** 2^32, past which a half carries. */
const HALF = 2 ** 32;

/** 2^16, past which a 16-bit part of a product carries. */
const PART = 2 ** 16;

/** The low half of the word at `word` of `view`. */
function low(view: DataView, word: number): number {
    return view.getUint32(8 * word, true);
}

/** The high half of the word at `word` of `view`. */
function high(view: DataView, word: number): number {
    return view.getUint32(8 * word + 4, true);
}

/** The word at `word` of `view` set to `upper` and `lower`, each taken modulo 2^32. */
function put(view: DataView, word: number, upper: number, lower: number): void {
    view.setUint32(8 * word, lower, true);
    view.setUint32(8 * word + 4, upper, true);
}

/** The word at `word` of `view` with the word `upper`:`lower` added, modulo 2^64. */
function add(view: DataView, word: number, upper: number, lower: number): void {
    const sum = low(view, word) + lower;
    put(view, word, high(view, word) + upper + Math.floor(sum / HALF), sum);
}

/**
 * The 64-bit product of two 32-bit numbers, as its high and its low half: each is split into 16-bit
 * halves, so that no part of the sum passes the 53 bits a number holds exactly.
 */
function product(one: number, other: number): [number, number] {
    const [oneLow, oneHigh] = [one & 0xffff, one >>> 16];
    const [otherLow, otherHigh] = [other & 0xffff, other >>> 16];
    const lowest = oneLow * otherLow;
    const middle = oneHigh * otherLow + oneLow * otherHigh + Math.floor(lowest / PART);
    return [
        oneHigh * otherHigh + Math.floor(middle / PART),
        (middle % PART) * PART + (lowest % PART),
    ];
}

/** The word at `word` of `view` XORed with the one at `other`, and turned right by `by` bits. */
function xorTurned(view: DataView, word: number, other: number, by: number): void {
    const upper = high(view, word) ^ high(view, other);
    const lower = low(view, word) ^ low(view, other);
    // A turn right by `by` bits is one left by `64 - by`.
    const [top, bottom] = turned64(upper, lower, 64 - by);
    put(view, word, top, bottom);
}

/**
 * What a quarter adds into the word at `into`: the word at `from` and, for BLAKE2b, a word of the
 * message, or, for Argon2, twice the product of the two words' low halves. `step` is which of the
 * quarter's four sums it is, and `quarter` which of the round's eight quarters.
 */
type Sum = (view: DataView, into: number, from: number, step: number, quarter: number) => void;

/** The four words of each quarter of a round: the columns, then the diagonals. */
const QUARTERS = [
    [0, 4, 8, 12],
    [1, 5, 9, 13],
    [2, 6, 10, 14],
    [3, 7, 11, 15],
    [0, 5, 10, 15],
    [1, 6, 11, 12],
    [2, 7, 8, 13],
    [3, 4, 9, 14],
] as const;

/**
 * One round of BLAKE2b's function over the sixteen words `place` finds in `view`, adding as `sum`
 * says: the round of a BLAKE2b block, and Argon2's permutation of a row or a column of a block.
 */
function round(view: DataView, place: (at: number) => number, sum: Sum): void {
    QUARTERS.forEach(([a, b, c, d], quarter) => {
        const [first, second, third, fourth] = [place(a), place(b), place(c), place(d)];
        sum(view, first, second, 0, quarter);
        xorTurned(view, fourth, first, 32);
        sum(view, third, fourth, 1, quarter);
        xorTurned(view, second, third, 24);
        sum(view, first, second, 2, quarter);
        xorTurned(view, fourth, first, 16);
        sum(view, third, fourth, 3, quarter);
        xorTurned(view, second, third, 63);
    });
}

/** BLAKE2b's words to start from, each as its high and its low half: SHA-512's. */
const IV = [
    [0x6a09e667, 0xf3bcc908],
    [0xbb67ae85, 0x84caa73b],
    [0x3c6ef372, 0xfe94f82b],
    [0xa54ff53a, 0x5f1d36f1],
    [0x510e527f, 0xade682d1],
    [0x9b05688c, 0x2b3e6c1f],
    [0x1f83d9ab, 0xfb41bd6b],
    [0x5be0cd19, 0x137e2179],
] as const;

/** The order each round of BLAKE2b reads the message's sixteen words in, a hex digit each. */
const SIGMA =
    '0123456789abcdefea489fd61c02b753b8c052fdae3671947931dcbe265a40f8905724afe1bc683d' +
    '2c6a0b834d75fe19c51fed4a0763928bdb7ec13950f4862a6fe9b308c2d714a5a2847615fb9e3cd0';

/** The BLAKE2b of `bytes`, `length` bytes of it (1 to 64), without a key. */
export function blake2b(bytes: Uint8Array, length: number): Bytes {
    const hash = new DataView(new ArrayBuffer(64));
    IV.forEach(([upper, lower], word) => {
        put(hash, word, upper, lower);
    });
    // The parameter block: the length, no key, a fan-out and a depth of one.
    put(hash, 0, high(hash, 0), low(hash, 0) ^ 0x01_01_00_00 ^ length);
    const state = new DataView(new ArrayBuffer(128));
    const blocks = Math.max(1, Math.ceil(bytes.length / 128));
    for (let block = 0; block < blocks; block += 1) {
        // The last block is filled out with zeros.
        const words = new Uint8Array(128);
        words.set(bytes.subarray(128 * block, 128 * block + 128));
        const message = new DataView(words.buffer);
        const last = block === blocks - 1;
        const counted = last ? bytes.length : 128 * (block + 1);
        IV.forEach(([upper, lower], word) => {
            put(state, word, high(hash, word), low(hash, word));
            put(state, word + 8, upper, lower);
        });
        // The count of bytes hashed, of which no message here reaches the high word.
        const [countHigh, countLow] = halves(counted);
        put(state, 12, high(state, 12) ^ countHigh, low(state, 12) ^ countLow);
        if (last) {
            put(state, 14, ~high(state, 14), ~low(state, 14));
        }
        for (let turn = 0; turn < 12; turn += 1) {
            round(
                state,
                (at) => at,
                (view, into, from, step, quarter) => {
                    add(view, into, high(view, from), low(view, from));
                    // The first and the third sum of a quarter add a word of the message.
                    if (step % 2 === 0) {
                        const at = 16 * (turn % 10) + 2 * quarter + step / 2;
                        const word = Number.parseInt(SIGMA.charAt(at), 16);
                        add(view, into, high(message, word), low(message, word));
                    }
                },
            );
        }
        for (let word = 0; word < 8; word += 1) {
            put(
                hash,
                word,
                high(hash, word) ^ high(state, word) ^ high(state, word + 8),
                low(hash, word) ^ low(state, word) ^ low(state, word + 8),
            );
        }
    }
    return new Uint8Array(hash.buffer.slice(0, length));
}

/** `value` as the four little-endian bytes Argon2 writes a number in. */
function le32(value: number): Bytes {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, value, true);
    return bytes;
}

/**
 * Argon2's hash of `bytes` to `length` bytes, H′: BLAKE2b itself up to 64 bytes, and past that a
 * chain of them, of which the first 32 bytes of each are kept and the last whole.
 */
function stretched(bytes: Uint8Array, length: number): Bytes {
    const first = joined([le32(length), bytes]);
    if (length <= 64) {
        return blake2b(first, length);
    }
    const chained = Math.ceil(length / 32) - 2;
    const out = new Uint8Array(length);
    let hash = blake2b(first, 64);
    out.set(hash.subarray(0, 32));
    for (let link = 1; link < chained; link += 1) {
        hash = blake2b(hash, 64);
        out.set(hash.subarray(0, 32), 32 * link);
    }
    out.set(blake2b(hash, length - 32 * chained), 32 * chained);
    return out;
}

/** The bytes of a block of Argon2's memory. */
const BLOCK = 1024;

/** The words of a block a compression works in, and what it keeps of its inputs meanwhile. */
const WORKING = new DataView(new ArrayBuffer(BLOCK));
const KEPT = new DataView(new ArrayBuffer(BLOCK));

/** Argon2's sum: the word at `from` and twice the product of the two words' low halves. */
function multiplied(view: DataView, into: number, from: number): void {
    const [upper, lower] = product(low(view, into), low(view, from));
    add(view, into, high(view, from), low(view, from));
    add(view, into, upper * 2 + Math.floor((lower * 2) / HALF), (lower * 2) % HALF);
}

/**
 * Argon2's compression of the blocks `x` and `y` into `into`: their XOR, permuted by row and then
 * by column, XORed with itself before it was, and, from the second pass, with what `into` held.
 * The two are read whole before `into` is written, so `into` may be one of them.
 */
function compress(x: DataView, y: DataView, into: DataView, kept: boolean): void {
    for (let at = 0; at < BLOCK; at += 4) {
        const mixed = x.getUint32(at, true) ^ y.getUint32(at, true);
        WORKING.setUint32(at, mixed, true);
        KEPT.setUint32(at, kept ? mixed ^ into.getUint32(at, true) : mixed, true);
    }
    for (let row = 0; row < 8; row += 1) {
        round(WORKING, (at) => 16 * row + at, multiplied);
    }
    for (let column = 0; column < 8; column += 1) {
        round(WORKING, (at) => 2 * column + 16 * (at >>> 1) + (at & 1), multiplied);
    }
    for (let at = 0; at < BLOCK; at += 4) {
        into.setUint32(at, KEPT.getUint32(at, true) ^ WORKING.getUint32(at, true), true);
    }
}

/** The high half of the 64-bit product of two 32-bit numbers. */
function productHigh(one: number, other: number): number {
    return product(one, other)[0];
}

/** How Argon2id fills its memory, and where it is in it. */
interface Filling {
    readonly memory: ArrayBuffer;
    readonly lanes: number;
    readonly passes: number;
    /** The blocks of a lane, and of a quarter of one. */
    readonly lane: number;
    readonly segment: number;
}

/** The block at `column` of the lane `lane`. */
function block(filling: Filling, lane: number, column: number): DataView {
    return new DataView(filling.memory, BLOCK * (filling.lane * lane + column), BLOCK);
}

/**
 * The column of the block the block at `index` of a segment is mixed with, from `random`, the low
 * half of its pseudo-random word: one of those the lane holds that is not being filled, the most
 * recent the likeliest.
 */
function referenced(
    filling: Filling,
    pass: number,
    slice: number,
    index: number,
    random: number,
    sameLane: boolean,
): number {
    const { lane, segment } = filling;
    // The blocks of the finished segments it may draw from: in the first pass the slices before
    // this one, none in the first, which so refers to its own lane alone; in a later pass every
    // segment but this one.
    const finished = pass === 0 ? slice * segment : lane - segment;
    // Of the segment being filled, its own lane's blocks made so far, the one before it left out;
    // of another lane's, none, and one less where the segment starts.
    const passed = index === 0 ? -1 : 0;
    const area = finished + (sameLane ? index - 1 : passed);
    const relative = area - 1 - productHigh(area, productHigh(random, random));
    // The slice after the last starts at the lane's length, which is its start modulo the lane.
    const start = pass === 0 ? 0 : (slice + 1) * segment;
    return (start + relative) % lane;
}

/**
 * The lane and the column of the block the block at `index` of the segment `slice` of `lane` is
 * mixed with, from the two halves of its pseudo-random word: the lane from the high half, but the
 * segment's own in the first slice of the first pass, which has no other lane's blocks yet, and the
 * column from the low half.
 */
function reference(
    filling: Filling,
    pass: number,
    slice: number,
    lane: number,
    index: number,
    [upper, lower]: readonly [number, number],
): [number, number] {
    const otherLane = pass === 0 && slice === 0 ? lane : upper % filling.lanes;
    return [otherLane, referenced(filling, pass, slice, index, lower, otherLane === lane)];
}

/** A block of zeros, the first input of the compression that makes the addresses. */
const ZERO = new DataView(new ArrayBuffer(BLOCK));

/**
 * A segment filled: the quarter `slice` of the lane `lane` in the pass `pass`. The first half of
 * the first pass draws the blocks it mixes from addresses worked out from where it is, which say
 * nothing of the password, and the rest from the block before, which is Argon2id's split.
 */
function fillSegment(filling: Filling, pass: number, slice: number, lane: number): void {
    const { lanes, segment } = filling;
    const independent = pass === 0 && slice < 2;
    const input = new DataView(new ArrayBuffer(BLOCK));
    const addresses = new DataView(new ArrayBuffer(BLOCK));
    [pass, lane, slice, filling.lane * lanes, filling.passes, 2].forEach((value, word) => {
        put(input, word, 0, value);
    });
    const nextAddresses = (): void => {
        put(input, 6, 0, low(input, 6) + 1);
        compress(ZERO, input, addresses, false);
        compress(ZERO, addresses, addresses, false);
    };
    let start = 0;
    if (pass === 0 && slice === 0) {
        // The first two blocks of each lane are made from the password before.
        start = 2;
        nextAddresses();
    }
    for (let index = start; index < segment; index += 1) {
        const column = slice * segment + index;
        const previous = block(filling, lane, column === 0 ? filling.lane - 1 : column - 1);
        if (independent && index % 128 === 0) {
            nextAddresses();
        }
        const source = independent ? addresses : previous;
        const word = independent ? index % 128 : 0;
        const pseudo = [high(source, word), low(source, word)] as const;
        const other = block(filling, ...reference(filling, pass, slice, lane, index, pseudo));
        // The first pass finds the block still zeros, which XOR with it leaves as they are.
        compress(previous, other, block(filling, lane, column), true);
    }
}

/**
 * The Argon2id hash of `password` with `salt`, `length` bytes of it, filling `memory` KiB in
 * `lanes` lanes `passes` times, one lane after another. The caller has held each to what Argon2
 * takes.
 */
export function argon2id(
    password: Uint8Array,
    salt: Uint8Array,
    memory: number,
    passes: number,
    lanes: number,
    length: number,
): Bytes {
    const start = blake2b(
        joined([
            le32(lanes),
            le32(length),
            le32(memory),
            le32(passes),
            le32(0x13),
            le32(2),
            le32(password.length),
            password,
            le32(salt.length),
            salt,
            le32(0),
            le32(0),
        ]),
        64,
    );
    const lane = Math.floor(memory / (4 * lanes)) * 4;
    const filling: Filling = {
        memory: new ArrayBuffer(BLOCK * lane * lanes),
        lanes,
        passes,
        lane,
        segment: lane / 4,
    };
    for (let at = 0; at < lanes; at += 1) {
        for (const column of [0, 1]) {
            const made = stretched(joined([start, le32(column), le32(at)]), BLOCK);
            new Uint8Array(filling.memory, BLOCK * (lane * at + column), BLOCK).set(made);
        }
    }
    for (let pass = 0; pass < passes; pass += 1) {
        for (let slice = 0; slice < 4; slice += 1) {
            for (let at = 0; at < lanes; at += 1) {
                fillSegment(filling, pass, slice, at);
            }
        }
    }
    const last = new DataView(new ArrayBuffer(BLOCK));
    for (let at = 0; at < lanes; at += 1) {
        const column = block(filling, at, lane - 1);
        for (let byte = 0; byte < BLOCK; byte += 4) {
            last.setUint32(byte, last.getUint32(byte) ^ column.getUint32(byte));
        }
    }
    return stretched(new Uint8Array(last.buffer), length);
}
