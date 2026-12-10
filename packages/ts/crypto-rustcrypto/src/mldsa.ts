// ML-DSA (FIPS 204), checked and never made, as the Rust implementation of the ports checks it.
//
// WebCrypto checks ML-DSA on few runtimes, and in a Worker on none, so the check is here and gives
// the same answer on each. A signature is checked as COSE and X.509 make one: of the message
// itself with an empty context, which is what the ports' callers sign with. The key and the
// signature are each checked against their parameter set's length first; a signature whose hint
// is not written in its one way, or whose response is out of its bounds, signed nothing.

import type { Bytes } from '@nightworksio/lunarlight-bytes';
import type { KeyKind } from '@nightworksio/lunarlight-crypto';

import { Shake, shake256 } from './shake.ts';

/** The prime every coefficient is taken modulo. */
const Q = 8_380_417;

/** How many coefficients a polynomial has. */
const N = 256;

/** How many low bits of `t` the public key drops. */
const DROPPED = 13;

/** The bytes of the seed `ρ` the matrix is drawn from, which the public key starts with. */
const SEED = 32;

/** The bytes a polynomial of the public key's `t1`, ten bits to a coefficient, is written in. */
const T1_BYTES = 320;

/** What FIPS 204's table 1 sets for each parameter set that a check reads. */
interface ParameterSet {
    /** The rows of the matrix, `k`. */
    readonly rows: number;
    /** The columns of the matrix, `ℓ`. */
    readonly columns: number;
    /** How many coefficients of the challenge are not zero, `τ`. */
    readonly ones: number;
    /** The bytes of the commitment's hash `c~`, `λ/4`. */
    readonly commitment: number;
    /** The bits of `γ1`, a power of two, the bound of the response. */
    readonly gamma1Bits: number;
    /** `γ2`, half the step the high bits are taken in. */
    readonly gamma2: number;
    /** `β`, the bound the response is kept below `γ1` by. */
    readonly beta: number;
    /** `ω`, the most hints a signature carries. */
    readonly hints: number;
}

const SETS: Readonly<Partial<Record<KeyKind, ParameterSet>>> = {
    ml_dsa_44: {
        rows: 4,
        columns: 4,
        ones: 39,
        commitment: 32,
        gamma1Bits: 17,
        gamma2: (Q - 1) / 88,
        beta: 78,
        hints: 80,
    },
    ml_dsa_65: {
        rows: 6,
        columns: 5,
        ones: 49,
        commitment: 48,
        gamma1Bits: 19,
        gamma2: (Q - 1) / 32,
        beta: 196,
        hints: 55,
    },
    ml_dsa_87: {
        rows: 8,
        columns: 7,
        ones: 60,
        commitment: 64,
        gamma1Bits: 19,
        gamma2: (Q - 1) / 32,
        beta: 120,
        hints: 75,
    },
};

/**
 * `ζ^BitRev8(m)` modulo `Q` for each `m` below 256, where `ζ = 1753` is a 512th root of unity: the
 * factors of the number-theoretic transform, in the order it takes them.
 */
const ZETAS: Int32Array = (() => {
    const powers = new Int32Array(N);
    let power = 1;
    for (let exponent = 0; exponent < N; exponent++) {
        powers[exponent] = power;
        power = (power * 1753) % Q;
    }
    return Int32Array.from({ length: N }, (_, m) => {
        let reversed = 0;
        for (let bit = 0; bit < 8; bit++) {
            reversed |= ((m >>> bit) & 1) << (7 - bit);
        }
        return powers[reversed] ?? 0;
    });
})();

/** `256^-1` modulo `Q`, which the inverse transform scales by. */
const INVERSE_N = 8_347_681;

/** The coefficient of `poly` at `at`; every place it is asked for is within the polynomial. */
function at(poly: Int32Array | Uint8Array, place: number): number {
    return poly[place] ?? 0;
}

/**
 * Whether `signature` is the signature of `message` by the ML-DSA key of the kind `kind` that is
 * encoded as `key`, with an empty context.
 */
export function mlDsaHolds(kind: KeyKind, key: Bytes, message: Bytes, signature: Bytes): boolean {
    return mlDsaHoldsIn(kind, key, new Uint8Array(), message, signature);
}

/**
 * Whether `signature` is the signature of `message` in `context` by the ML-DSA key of the kind
 * `kind` that is encoded as `key`, as FIPS 204's `ML-DSA.Verify` answers it: the one check the
 * ports make, with the context FIPS 204's own vectors give, so that those vectors hold this very
 * code.
 */
export function mlDsaHoldsIn(
    kind: KeyKind,
    key: Bytes,
    context: Bytes,
    message: Bytes,
    signature: Bytes,
): boolean {
    const set = SETS[kind];
    if (set === undefined || context.length > 255) {
        return false;
    }
    const zBits = set.gamma1Bits + 1;
    const zBytes = set.columns * 32 * zBits;
    if (
        key.length !== SEED + set.rows * T1_BYTES ||
        signature.length !== set.commitment + zBytes + set.hints + set.rows
    ) {
        return false;
    }
    const commitment = signature.subarray(0, set.commitment);
    const hints = hintsOf(signature.subarray(set.commitment + zBytes), set.rows, set.hints);
    const response: Int32Array[] = [];
    for (let column = 0; column < set.columns; column++) {
        const written = unpacked(signature, set.commitment + column * 32 * zBits, zBits);
        const z = responseOf(written, set.gamma1Bits, set.beta);
        if (z === undefined) {
            return false;
        }
        response.push(ntt(z));
    }
    if (hints === undefined) {
        return false;
    }
    const tr = shake256(64, key);
    const prefix = Uint8Array.of(0, context.length);
    const mu = shake256(64, tr, prefix, context, message);
    const challenge = ntt(ball(commitment, set.ones));
    const seed = key.subarray(0, SEED);
    const w1Bits = set.gamma2 === (Q - 1) / 88 ? 6 : 4;
    const w1 = new Uint8Array((set.rows * N * w1Bits) / 8);
    for (let row = 0; row < set.rows; row++) {
        const sum = new Int32Array(N);
        response.forEach((z, column) => {
            const entry = uniform(seed, column, row);
            for (let i = 0; i < N; i++) {
                sum[i] = (at(sum, i) + product(at(entry, i), at(z, i))) % Q;
            }
        });
        const t1 = unpacked(key, SEED + row * T1_BYTES, 10).map((value) => (value << DROPPED) % Q);
        const shifted = ntt(t1);
        for (let i = 0; i < N; i++) {
            sum[i] = (at(sum, i) - product(at(challenge, i), at(shifted, i)) + Q) % Q;
        }
        const approximate = inverseNtt(sum);
        const high = approximate.map((r, i) =>
            highBits(r, hints[row]?.has(i) ?? false, set.gamma2),
        );
        packInto(w1, row * ((N * w1Bits) / 8), high, w1Bits);
    }
    const again = shake256(set.commitment, mu, w1);
    return again.every((byte, i) => byte === at(commitment, i));
}

/** `a * b` modulo `Q`, which a number holds exactly, as each is below 2^23. */
function product(a: number, b: number): number {
    return (a * b) % Q;
}

/**
 * The 256 coefficients of `bits` bits each that `bytes` holds from `from`, each from its lowest
 * bit, as FIPS 204's `SimpleBitUnpack` reads them.
 */
function unpacked(bytes: Bytes, from: number, bits: number): Int32Array {
    const coefficients = new Int32Array(N);
    const mask = (1 << bits) - 1;
    let [held, count, next] = [0, 0, from];
    for (let i = 0; i < N; i++) {
        while (count < bits) {
            held |= at(bytes, next) << count;
            next += 1;
            count += 8;
        }
        coefficients[i] = held & mask;
        held >>>= bits;
        count -= bits;
    }
    return coefficients;
}

/** `coefficients` written into `bytes` from `from`, `bits` bits each, as `SimpleBitPack` writes them. */
function packInto(bytes: Uint8Array, from: number, coefficients: Int32Array, bits: number): void {
    let [held, count, next] = [0, 0, from];
    for (const coefficient of coefficients) {
        held |= coefficient << count;
        count += bits;
        while (count >= 8) {
            bytes[next] = held;
            next += 1;
            held >>>= 8;
            count -= 8;
        }
    }
}

/**
 * The response `z` of the coefficients `written`, each written as `γ1 - z`, and taken modulo `Q`;
 * or nothing where one is not below `γ1 - β` either way, as a signature's response always is.
 */
export function responseOf(
    written: Int32Array,
    gamma1Bits: number,
    beta: number,
): Int32Array | undefined {
    const gamma1 = 1 << gamma1Bits;
    const z = written.map((value) => gamma1 - value);
    if (z.some((coefficient) => Math.abs(coefficient) >= gamma1 - beta)) {
        return undefined;
    }
    return z.map((coefficient) => (coefficient + Q) % Q);
}

/**
 * The places of the hints of each of `rows` rows that `written` holds, at most `most` in all, as
 * `HintBitUnpack` reads them, or nothing where they are not written in their one way: each row's
 * places rising, its end no less than the one before and at most `most`, and the places past the
 * last one zero. Read any other way, one signature would have more than one spelling.
 */
export function hintsOf(written: Bytes, rows: number, most: number): Set<number>[] | undefined {
    const read: Set<number>[] = [];
    let index = 0;
    for (let row = 0; row < rows; row++) {
        const end = at(written, most + row);
        if (end < index || end > most) {
            return undefined;
        }
        const places = new Set<number>();
        for (const first = index; index < end; index++) {
            if (index > first && at(written, index - 1) >= at(written, index)) {
                return undefined;
            }
            places.add(at(written, index));
        }
        read.push(places);
    }
    return written.subarray(index, most).every((byte) => byte === 0) ? read : undefined;
}

/**
 * The challenge of `commitment`, `SampleInBall`: `ones` coefficients of 1 or -1, each placed by a
 * shuffle that SHAKE256 draws, its signs the first eight bytes it draws. A -1 is written as `Q - 1`.
 */
function ball(commitment: Bytes, ones: number): Int32Array {
    const shake = new Shake(256).absorb(commitment);
    const signs = shake.squeeze(8);
    const challenge = new Int32Array(N);
    for (let i = N - ones; i < N; i++) {
        let j = N;
        while (j > i) {
            j = at(shake.squeeze(1), 0);
        }
        const sign = i + ones - N;
        challenge[i] = at(challenge, j);
        challenge[j] = ((at(signs, sign >>> 3) >>> (sign & 7)) & 1) === 1 ? Q - 1 : 1;
    }
    return challenge;
}

/**
 * The entry of the matrix at `row` and `column`, in the transform's domain, as `RejNTTPoly` draws
 * it from SHAKE128 of the seed, the column and the row: three bytes at a time, the top bit of the
 * third dropped, a number of 23 bits taken where it is below `Q`.
 */
function uniform(seed: Bytes, column: number, row: number): Int32Array {
    const shake = new Shake(128).absorb(seed).absorb(Uint8Array.of(column, row));
    const entry = new Int32Array(N);
    let filled = 0;
    while (filled < N) {
        // A block of SHAKE128 is 168 bytes, a whole number of threes.
        const block = shake.squeeze(168);
        for (let i = 0; i < block.length && filled < N; i += 3) {
            const drawn = fromThreeBytes(at(block, i), at(block, i + 1), at(block, i + 2));
            if (drawn !== undefined) {
                entry[filled] = drawn;
                filled += 1;
            }
        }
    }
    return entry;
}

/**
 * The coefficient three bytes draw, as `CoeffFromThreeBytes`: a number of 23 bits, the top bit of
 * the third byte dropped, or nothing where it is not below `Q`.
 */
export function fromThreeBytes(first: number, second: number, third: number): number | undefined {
    const drawn = first | (second << 8) | ((third & 0x7f) << 16);
    return drawn < Q ? drawn : undefined;
}

/** The number-theoretic transform of `poly`, each coefficient below `Q`, as FIPS 204's `NTT`. */
function ntt(poly: Int32Array): Int32Array {
    const w = Int32Array.from(poly);
    let m = 0;
    for (let length = 128; length >= 1; length >>>= 1) {
        for (let start = 0; start < N; start += 2 * length) {
            m += 1;
            const zeta = at(ZETAS, m);
            for (let j = start; j < start + length; j++) {
                const t = product(zeta, at(w, j + length));
                w[j + length] = (at(w, j) - t + Q) % Q;
                w[j] = (at(w, j) + t) % Q;
            }
        }
    }
    return w;
}

/** The inverse of {@link ntt}, as FIPS 204's `NTT^-1`. */
function inverseNtt(poly: Int32Array): Int32Array {
    const w = Int32Array.from(poly);
    let m = N;
    for (let length = 1; length < N; length <<= 1) {
        for (let start = 0; start < N; start += 2 * length) {
            m -= 1;
            const zeta = Q - at(ZETAS, m);
            for (let j = start; j < start + length; j++) {
                const t = at(w, j);
                w[j] = (t + at(w, j + length)) % Q;
                w[j + length] = product(zeta, (t - at(w, j + length) + Q) % Q);
            }
        }
    }
    return w.map((coefficient) => product(coefficient, INVERSE_N));
}

/**
 * The high bits of `r`, moved one step where `hint` says to, as FIPS 204's `UseHint`: `r` is split
 * as `Decompose` splits it, into a multiple of `2γ2` and a remainder in `(-γ2, γ2]`, with the one
 * multiple that would reach `Q - 1` taken as zero. `Decompose` takes one from the remainder then,
 * which leaves it no greater than zero either way, and that is all a hint asks of it.
 */
export function highBits(r: number, hint: boolean, gamma2: number): number {
    const steps = (Q - 1) / (2 * gamma2);
    let low = r % (2 * gamma2);
    if (low > gamma2) {
        low -= 2 * gamma2;
    }
    const high = r - low === Q - 1 ? 0 : (r - low) / (2 * gamma2);
    if (!hint) {
        return high;
    }
    return low > 0 ? (high + 1) % steps : (high - 1 + steps) % steps;
}
