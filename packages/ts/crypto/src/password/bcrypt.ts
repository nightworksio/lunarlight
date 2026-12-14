// bcrypt's expensive key setup of Blowfish and the text it encrypts under it, as the Rust crate
// makes a bcrypt hash. No platform carries Blowfish, so the few lines are here.
//
// Blowfish starts from the hexadecimal digits of π's fraction: 18 words of its key schedule and
// four tables of 256. Rather than 4 KiB of digits, they are worked out once, when bcrypt is first
// asked for, from Machin's formula in integers wide enough to hold them all.

/** The words Blowfish starts from: 18 of its key schedule, then its four tables of 256. */
const WORDS = 18 + 4 * 256;

/** The bits past those words π is worked out to, so that no rounding reaches them. */
const GUARD = 64n;

/** The arctangent of 1/`x`, as a number of `scale`, each term rounded down. */
function arctangentOf(x: bigint, scale: bigint): bigint {
    let power = scale / x;
    let sum = power;
    let odd = 3n;
    let sign = -1n;
    while (power !== 0n) {
        power /= x * x;
        sum += sign * (power / odd);
        odd += 2n;
        sign = -sign;
    }
    return sum;
}

/** The first {@link WORDS} words of π's fraction: π = 16·atan(1/5) − 4·atan(1/239). */
function worked(): DataView {
    const bits = BigInt(WORDS * 32);
    const scale = 1n << (bits + GUARD);
    const pi = 16n * arctangentOf(5n, scale) - 4n * arctangentOf(239n, scale);
    // The fraction starts 0x243f, so it is written in all of its digits.
    const written = ((pi - 3n * scale) >> GUARD).toString(16);
    const words = new DataView(new ArrayBuffer(WORDS * 4));
    for (let word = 0; word < WORDS; word += 1) {
        words.setUint32(4 * word, Number.parseInt(written.slice(8 * word, 8 * word + 8), 16));
    }
    return words;
}

/**
 * The words Blowfish starts from: worked out the first time they are asked for, when this is
 * replaced by what answers them at once.
 */
let piWords = (): DataView => {
    const words = worked();
    piWords = () => words;
    return words;
};

/** Blowfish's state, its key schedule and its four tables, as one run of big-endian words. */
class Blowfish {
    readonly #words: DataView;

    constructor() {
        this.#words = new DataView(piWords().buffer.slice(0));
    }

    #word(at: number): number {
        return this.#words.getUint32(4 * at);
    }

    /** Blowfish's round function: the four tables looked up by the four bytes of `half`. */
    #mixed(half: number): number {
        const first = this.#word(18 + (half >>> 24));
        const second = this.#word(18 + 256 + ((half >>> 16) & 0xff));
        const third = this.#word(18 + 512 + ((half >>> 8) & 0xff));
        const fourth = this.#word(18 + 768 + (half & 0xff));
        return ((((first + second) >>> 0) ^ third) + fourth) >>> 0;
    }

    /** The block `left`:`right` encrypted: sixteen rounds, then the schedule's last two words. */
    encrypted(left: number, right: number): [number, number] {
        let [l, r] = [left, right];
        for (let round = 0; round < 16; round += 1) {
            l = (l ^ this.#word(round)) >>> 0;
            r = (r ^ this.#mixed(l)) >>> 0;
            [l, r] = [r, l];
        }
        return [(r ^ this.#word(17)) >>> 0, (l ^ this.#word(16)) >>> 0];
    }

    /**
     * The key schedule XORed with `key`, read round and round, and then every word of the state
     * replaced, two at a time, by the encryption of the two before, each XORed first with the next
     * two words of `salt`, read round and round, where there is a salt.
     */
    expanded(key: DataView, salt?: DataView): void {
        const keyAt = { at: 0 };
        for (let word = 0; word < 18; word += 1) {
            this.#words.setUint32(4 * word, this.#word(word) ^ streamed(key, keyAt));
        }
        const saltAt = { at: 0 };
        let [left, right] = [0, 0];
        for (let word = 0; word < WORDS; word += 2) {
            if (salt !== undefined) {
                left ^= streamed(salt, saltAt);
                right ^= streamed(salt, saltAt);
            }
            [left, right] = this.encrypted(left >>> 0, right >>> 0);
            this.#words.setUint32(4 * word, left);
            this.#words.setUint32(4 * word + 4, right);
        }
    }
}

/** The next four bytes of `bytes` from `from.at`, read round and round, as a big-endian word. */
function streamed(bytes: DataView, from: { at: number }): number {
    let word = 0;
    for (let byte = 0; byte < 4; byte += 1) {
        word = ((word << 8) | bytes.getUint8(from.at)) >>> 0;
        from.at = (from.at + 1) % bytes.byteLength;
    }
    return word;
}

/** The text bcrypt encrypts 64 times, `OrpheanBeholderScryDoubt`, as three blocks of two words. */
const ORPHEAN = [
    [0x4f727068, 0x65616e42],
    [0x65686f6c, 0x64657253],
    [0x63727944, 0x6f756274],
] as const;

/**
 * The 23 bytes bcrypt writes of `password` at `cost` under the 16 bytes of `salt`: the key is the
 * password's first 72 bytes and the NUL that ends it where there is room for one; it is set up
 * with the salt, then again with the key and the salt in turn 2^cost times, and the text is
 * encrypted 64 times under it, of which the first 23 bytes are kept. The caller has held the cost
 * to 4 to 31 and the salt to 16 bytes.
 */
export function bcrypt(cost: number, salt: Uint8Array, password: Uint8Array): Uint8Array {
    const taken = password.subarray(0, 72);
    const bytes = new Uint8Array(Math.min(taken.length + 1, 72));
    bytes.set(taken);
    const key = new DataView(bytes.buffer);
    const salted = new DataView(salt.buffer, salt.byteOffset, salt.byteLength);
    const state = new Blowfish();
    state.expanded(key, salted);
    for (let round = 0; round < 2 ** cost; round += 1) {
        state.expanded(key);
        state.expanded(salted);
    }
    const out = new DataView(new ArrayBuffer(24));
    ORPHEAN.forEach(([first, second], pair) => {
        let [left, right]: [number, number] = [first, second];
        for (let time = 0; time < 64; time += 1) {
            [left, right] = state.encrypted(left, right);
        }
        out.setUint32(8 * pair, left);
        out.setUint32(8 * pair + 4, right);
    });
    bytes.fill(0);
    // The 24th byte is no part of the hash, but it was encrypted with the rest: it is wiped with
    // the buffer once the 23 are copied out.
    const encrypted = new Uint8Array(out.buffer);
    const hash = encrypted.slice(0, 23);
    encrypted.fill(0);
    return hash;
}
