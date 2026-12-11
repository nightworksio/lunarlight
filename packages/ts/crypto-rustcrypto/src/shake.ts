// SHAKE128 and SHAKE256 (FIPS 202), the extendable-output functions ML-DSA is built on. WebCrypto
// has neither, so the permutation is here: each of Keccak's 64-bit lanes is held as two 32-bit
// words, the low one first, since a number holds 32 bits for its bitwise operators and a bigint is
// many times slower.

/** How many rounds the permutation takes. */
const ROUNDS = 24;

/**
 * How far each lane is turned in the step FIPS 202 calls ρ, by the lane's place `x + 5y`. None is
 * 32, so a turn is a swap of the two words, a turn of fewer than 32 bits, or both.
 */
const OFFSETS = Uint8Array.of(
    0,
    1,
    62,
    28,
    27,
    36,
    44,
    6,
    55,
    20,
    3,
    10,
    43,
    25,
    39,
    41,
    45,
    15,
    21,
    8,
    18,
    2,
    61,
    56,
    14,
);

/**
 * The constant each round adds to the first lane, the low word and then the high one of each, made
 * as FIPS 202's `rc` makes its bits: by a shift register of eight bits whose lowest bit is the
 * output, taken at bit `2^j - 1` of the round's constant for `j` from 0 to 6.
 */
const CONSTANTS: Uint32Array = (() => {
    const constants = new Uint32Array(2 * ROUNDS);
    let register = 1;
    // Stryker disable next-line EqualityOperator: a round past the last writes past the end of the constants, which a Uint32Array passes over, and reads none.
    for (let round = 0; round < ROUNDS; round++) {
        for (let j = 0; j < 7; j++) {
            if ((register & 1) === 1) {
                const bit = (1 << j) - 1;
                const word = 2 * round + (bit >>> 5);
                constants[word] = word32(constants, word) ^ (1 << (bit & 31));
            }
            // The register's top bit falls off and is added back at the taps of x^8+x^6+x^5+x^4+1.
            register = ((register << 1) ^ ((register >>> 7) * 0x71)) & 0xff;
        }
    }
    return constants;
})();

/** The word of `words` at `at`; every place it is asked for is within the words. */
function word32(words: Uint32Array, at: number): number {
    return Number(words[at]);
}

/** Keccak-f[1600] on the 25 lanes of `state`, each as its low word and then its high one. */
function permute(state: Uint32Array): void {
    const columns = new Uint32Array(10);
    const turned = new Uint32Array(50);
    for (let round = 0; round < ROUNDS; round++) {
        // θ: each column's parity, and each lane given that of the column before it and of the
        // column after it turned by one bit.
        // Stryker disable next-line EqualityOperator: a column past the last is written past the end of the columns, which a Uint32Array passes over, and is read by none.
        for (let at = 0; at < 10; at++) {
            columns[at] =
                word32(state, at) ^
                word32(state, at + 10) ^
                word32(state, at + 20) ^
                word32(state, at + 30) ^
                word32(state, at + 40);
        }
        for (let x = 0; x < 5; x++) {
            const [before, after] = [2 * ((x + 4) % 5), 2 * ((x + 1) % 5)];
            const [low, high] = [word32(columns, after), word32(columns, after + 1)];
            const addedLow = word32(columns, before) ^ ((low << 1) | (high >>> 31));
            const addedHigh = word32(columns, before + 1) ^ ((high << 1) | (low >>> 31));
            // Stryker disable next-line EqualityOperator: a lane past the last is written past the end of the state, which a Uint32Array passes over.
            for (let lane = x; lane < 25; lane += 5) {
                state[2 * lane] = word32(state, 2 * lane) ^ addedLow;
                state[2 * lane + 1] = word32(state, 2 * lane + 1) ^ addedHigh;
            }
        }
        // ρ and π: the lane at (x, y) turned by its offset and moved to (y, 2x + 3y).
        for (let lane = 0; lane < 25; lane++) {
            const [x, y] = [lane % 5, Math.floor(lane / 5)];
            const offset = Number(OFFSETS[lane]);
            let [low, high] = [word32(state, 2 * lane), word32(state, 2 * lane + 1)];
            // A turn by 32 bits or more, up to 63, swaps the words.
            if ((offset & 32) !== 0) {
                [low, high] = [high, low];
            }
            const by = offset & 31;
            if (by !== 0) {
                [low, high] = [
                    (low << by) | (high >>> (32 - by)),
                    (high << by) | (low >>> (32 - by)),
                ];
            }
            const to = y + 5 * ((2 * x + 3 * y) % 5);
            turned[2 * to] = low;
            turned[2 * to + 1] = high;
        }
        // χ: each lane given the lane after the next where the next is clear, along its row.
        // Stryker disable next-line EqualityOperator: a lane past the last is written past the end of the state, which a Uint32Array passes over, of words past the end of those turned, which are read as none.
        for (let lane = 0; lane < 25; lane++) {
            const row = lane - (lane % 5);
            const next = 2 * (row + ((lane + 1) % 5));
            const nextButOne = 2 * (row + ((lane + 2) % 5));
            state[2 * lane] =
                word32(turned, 2 * lane) ^ (~word32(turned, next) & word32(turned, nextButOne));
            state[2 * lane + 1] =
                word32(turned, 2 * lane + 1) ^
                (~word32(turned, next + 1) & word32(turned, nextButOne + 1));
        }
        // ι
        state[0] = word32(state, 0) ^ word32(CONSTANTS, 2 * round);
        state[1] = word32(state, 1) ^ word32(CONSTANTS, 2 * round + 1);
    }
}

/**
 * SHAKE128 or SHAKE256: the bytes handed to {@link Shake.absorb}, then as many bytes of output as
 * {@link Shake.squeeze} is asked for, each call going on where the one before stopped. Nothing is
 * absorbed once output has been squeezed, which is all ML-DSA asks of it.
 */
export class Shake {
    /** The 25 lanes, each as its low word and then its high one. */
    readonly #state = new Uint32Array(50);
    /** How many bytes of the state a block is: 168 for SHAKE128, 136 for SHAKE256. */
    readonly #rate: number;
    /** Where in the block the next byte is absorbed or squeezed. */
    #at = 0;
    #squeezing = false;

    /** A SHAKE of `strength` bits of security: 128 or 256. */
    constructor(strength: 128 | 256) {
        this.#rate = 200 - strength / 4;
    }

    /** Adds `bytes` after those before them, and answers this SHAKE for the next. */
    absorb(bytes: Uint8Array): this {
        for (const byte of bytes) {
            this.#add(this.#at, byte);
            this.#at += 1;
            if (this.#at === this.#rate) {
                permute(this.#state);
                this.#at = 0;
            }
        }
        return this;
    }

    /** The next `length` bytes of output. */
    squeeze(length: number): Uint8Array {
        if (!this.#squeezing) {
            // SHAKE's two bits of domain, then the padding of a 1 bit, zeros and a 1 bit.
            this.#add(this.#at, 0x1f);
            this.#add(this.#rate - 1, 0x80);
            this.#at = this.#rate;
            this.#squeezing = true;
        }
        const output = new Uint8Array(length);
        for (let at = 0; at < length; at++) {
            if (this.#at === this.#rate) {
                permute(this.#state);
                this.#at = 0;
            }
            output[at] = word32(this.#state, this.#at >>> 2) >>> (8 * (this.#at & 3));
            this.#at += 1;
        }
        return output;
    }

    /** `byte` added to the byte of the state at `at`, a lane's bytes running from its lowest. */
    #add(at: number, byte: number): void {
        const word = at >>> 2;
        this.#state[word] = word32(this.#state, word) ^ (byte << (8 * (at & 3)));
    }
}

/** The first `length` bytes SHAKE256 makes of `parts`, absorbed one after another. */
export function shake256(length: number, ...parts: readonly Uint8Array[]): Uint8Array {
    const shake = new Shake(256);
    for (const part of parts) {
        shake.absorb(part);
    }
    return shake.squeeze(length);
}
