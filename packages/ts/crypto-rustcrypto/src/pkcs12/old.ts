// The two ciphers older PKCS#12 bundles are encrypted with, triple DES (FIPS 46-3) and RC2 (RFC
// 2268), which WebCrypto does not carry, decrypting alone: nothing is written under either. A
// bundle is read under them only where its caller names each, and only once its MAC holds, so the
// time a block takes, which its table lookups make depend on the key, tells nobody anything they
// could not read already.

import { type Bytes, joined } from '@nightworksio/lunarlight-shared';

/** One block of eight bytes decrypted. */
export type Block = (block: Bytes) => Bytes;

/** The bytes of a block of either cipher, and of its IV. */
export const OLD_BLOCK = 8;

/** Where each bit of a block goes before DES's first round, the inverse of which ends its last. */
const INITIAL: readonly number[] = Array.from(
    { length: 64 },
    (_, at) => (at >> 3 < 4 ? 57 : 48) + 2 * (at >> 3) - 8 * (at & 7),
);

/** Which bit of half a block each of the 48 bits a round takes is: every one, its edges twice. */
const EXPANDED: readonly number[] = Array.from(
    { length: 48 },
    (_, at) => (4 * Math.floor(at / 6) + (at % 6) + 31) % 32,
);

/** The substitution of each six bits of a round, by its row and column, as hexadecimal digits. */
const SUBSTITUTED: readonly string[] = [
    'e4d12fb83a6c59070f74e2d1a6cb953841e8d62bfc973a50fc8249175b3ea06d',
    'f18e6b34972dc05a3d47f28ec01a69b50e7ba4d158c6932fd8a13f42b67c05e9',
    'a09e63f51dc7b428d709346a285ecbf1d6498f30b12c5ae71ad069874fe3b52c',
    '7de3069a1285bc4fd8b56f03472c1ae9a690cb7df13e52843f06a1d8945bc72e',
    '2c417ab6853fd0e9eb2c47d150fa3986421bad78f9c5630eb8c71e2d6f09a453',
    'c1af92680d34e75baf427c9561de0b389ef528c3704a1db6432c95fabe17608d',
    '4b2ef08d3c975a61d0b7491ae35c2f8614bdc37eaf6805926bd814a7950fe23c',
    'd2846fb1a93e50c71fd8a374c56b0e927b419ce206adf35821e74a8dfc90356b',
];

/** Which bit of what is substituted each bit of a round is, counted from one. */
const PERMUTED: readonly number[] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19, 13,
    30, 6, 22, 11, 4, 25,
];

/** Which bits of a key its two halves are, counted from one: its parity is left out. */
const HALVES: readonly number[] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3, 60,
    52, 44, 36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29,
    21, 13, 5, 28, 20, 12, 4,
];

/** Which bits of the two halves a round's key is, counted from one. */
const CHOSEN: readonly number[] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2, 41, 52,
    31, 37, 47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];

/** How far each half is turned before each round's key is taken. */
const TURNED: readonly number[] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

/** The permutation of RC2's key expansion, taken from the digits of π. */
const PI: Bytes = Uint8Array.from([
    217, 120, 249, 196, 25, 221, 181, 237, 40, 233, 253, 121, 74, 160, 216, 157, 198, 126, 55, 131,
    43, 118, 83, 142, 98, 76, 100, 136, 68, 139, 251, 162, 23, 154, 89, 245, 135, 179, 79, 19, 97,
    69, 109, 141, 9, 129, 125, 50, 189, 143, 64, 235, 134, 183, 123, 11, 240, 149, 33, 34, 92, 107,
    78, 130, 84, 214, 101, 147, 206, 96, 178, 28, 115, 86, 192, 20, 167, 140, 241, 220, 18, 117,
    202, 31, 59, 190, 228, 209, 66, 61, 212, 48, 163, 60, 182, 38, 111, 191, 14, 218, 70, 105, 7,
    87, 39, 242, 29, 155, 188, 148, 67, 3, 248, 17, 199, 246, 144, 239, 62, 231, 6, 195, 213, 47,
    200, 102, 30, 215, 8, 232, 234, 222, 128, 82, 238, 247, 132, 170, 114, 172, 53, 77, 106, 42,
    150, 26, 210, 113, 90, 21, 73, 116, 75, 159, 208, 94, 4, 24, 164, 236, 194, 224, 65, 110, 15,
    81, 203, 204, 36, 145, 175, 80, 161, 244, 112, 57, 153, 124, 58, 133, 35, 184, 180, 122, 252, 2,
    54, 91, 37, 85, 151, 49, 45, 93, 250, 152, 227, 138, 146, 174, 5, 223, 41, 16, 103, 108, 186,
    201, 211, 0, 230, 207, 225, 158, 168, 44, 99, 22, 1, 63, 88, 226, 137, 169, 13, 56, 52, 27, 171,
    51, 255, 176, 187, 72, 12, 95, 185, 177, 205, 46, 197, 243, 219, 71, 229, 165, 156, 119, 10,
    166, 32, 104, 254, 127, 193, 173,
]);

/** The bits of `bytes`, the highest of each first. */
function bitsOf(bytes: Bytes): number[] {
    return Array.from(bytes).flatMap((byte) =>
        Array.from({ length: 8 }, (_, at) => (byte >> (7 - at)) & 1),
    );
}

/** The bits of `bits` at the places `places`, counted from `from`. */
function taken(bits: readonly number[], places: readonly number[], from: number): number[] {
    return places.map((place) => Number(bits[place - from]));
}

/** `half` of a key turned by `by` bits to the left. */
function rotated(half: readonly number[], by: number): number[] {
    return half.map((_, at) => Number(half[(at + by) % half.length]));
}

/** The key of each of DES's rounds of the eight bytes `key`, the first round's first. */
function schedule(key: Bytes): number[][] {
    const halves = taken(bitsOf(key), HALVES, 1);
    let [left, right] = [halves.slice(0, 28), halves.slice(28)];
    return TURNED.map((by) => {
        left = rotated(left, by);
        right = rotated(right, by);
        return taken([...left, ...right], CHOSEN, 1);
    });
}

/** The bits of a block through DES under the keys of its rounds, `keys`, in their order. */
function des(keys: readonly (readonly number[])[], block: readonly number[]): number[] {
    const first = taken(block, INITIAL, 0);
    // Of the left half its first 32 bits are read, as many as a round has.
    let [left, right] = [first, first.slice(32)];
    for (const key of keys) {
        const mixed = taken(right, EXPANDED, 0).map((bit, at) => bit ^ Number(key[at]));
        const substituted = SUBSTITUTED.flatMap((box, at) => {
            // The row is the first bit and the last, and the column the four between.
            const six = mixed.slice(6 * at, 6 * at + 6).join('');
            const place = Number.parseInt(six.slice(0, 1) + six.slice(5) + six.slice(1, 5), 2);
            return bitsOf(Uint8Array.of(Number.parseInt(box.charAt(place), 16))).slice(4);
        });
        const next = taken(substituted, PERMUTED, 1).map((bit, at) => bit ^ Number(left[at]));
        [left, right] = [right, next];
    }
    const last = [...right, ...left];
    const out = new Uint8Array(64);
    for (const [at, place] of INITIAL.entries()) {
        out[place] = Number(last[at]);
    }
    return Array.from(out);
}

/**
 * Triple DES under the three keys `key` is, 24 bytes with their parity: each block encrypted with
 * the first, decrypted with the second and encrypted with the third, so decrypted the other way.
 */
export function tripleDes(key: Bytes): Block {
    const steps = [
        schedule(key.subarray(16)).toReversed(),
        schedule(key.subarray(8, 16)),
        schedule(key.subarray(0, 8)).toReversed(),
    ];
    return (block) => {
        const bits = steps.reduce((held, keys) => des(keys, held), bitsOf(block));
        return Uint8Array.from({ length: OLD_BLOCK }, (_, at) =>
            Number.parseInt(bits.slice(8 * at, 8 * at + 8).join(''), 2),
        );
    };
}

/** How far each word of RC2 is turned as it is mixed. */
const MIXED: readonly number[] = [1, 2, 3, 5];

/** RC2 under `key`, whose effective length is its own. */
export function rc2(key: Bytes): Block {
    const words = expanded(key);
    return (block) => {
        const held = new DataView(block.slice().buffer);
        const word = (at: number): number => held.getUint16(2 * (at & 3), true);
        // The words from the last to the first, each made less by what `less` says of it.
        const each = (less: (at: number) => number, turned: boolean): void => {
            for (const at of [3, 2, 1, 0]) {
                const by = turned ? Number(MIXED[at]) : 0;
                const back = (word(at) >> by) | (word(at) << (16 - by));
                held.setUint16(2 * at, back - less(at), true);
            }
        };
        for (let round = 15; round >= 0; round -= 1) {
            // The word two on is the word two back, as there are four.
            each(
                (at) =>
                    words.getUint16(8 * round + 2 * at, true) +
                    (word(at + 3) & word(at ^ 2)) +
                    (~word(at + 3) & word(at + 1)),
                true,
            );
            // Two rounds of mashing stand among those of mixing, after five and six of them.
            if (round === 11 || round === 5) {
                each((at) => words.getUint16(2 * (word(at + 3) & 63), true), false);
            }
        }
        return new Uint8Array(held.buffer);
    };
}

/** The 64 words of RC2's expanded key, as RFC 2268's section 2 expands `key`. */
function expanded(key: Bytes): DataView<ArrayBuffer> {
    const held = new Uint8Array(128);
    held.set(key);
    const byte = (at: number): number => Number(held[at]);
    for (const at of held.keys()) {
        if (at >= key.length) {
            held[at] = Number(PI[(byte(at - 1) + byte(at - key.length)) & 0xff]);
        }
    }
    const start = 128 - key.length;
    held[start] = Number(PI[byte(start)]);
    for (let at = start - 1; at >= 0; at -= 1) {
        held[at] = Number(PI[byte(at + 1) ^ byte(at + key.length)]);
    }
    return new DataView(held.buffer);
}

/**
 * What `sealed` holds in CBC from `iv`, each block decrypted by `block`, with PKCS#7's padding
 * taken off, or nothing where the IV is no block, `sealed` is not whole ones or the padding is not
 * whole.
 */
export function cbcOpened(block: Block, iv: Bytes, sealed: Bytes): Bytes | undefined {
    if (iv.length !== OLD_BLOCK || sealed.length % OLD_BLOCK !== 0) {
        return undefined;
    }
    const links = joined([iv, sealed]);
    const plain = new Uint8Array(sealed.length);
    for (let at = 0; at < sealed.length; at += OLD_BLOCK) {
        const opened = block(sealed.subarray(at, at + OLD_BLOCK));
        plain.set(
            opened.map((byte, within) => byte ^ Number(links[at + within])),
            at,
        );
    }
    const padding = plain.at(-1) ?? 0;
    const kept = plain.length - padding;
    const whole =
        padding >= 1 &&
        padding <= OLD_BLOCK &&
        plain.subarray(kept).every((byte) => byte === padding);
    return whole ? plain.subarray(0, kept) : undefined;
}
