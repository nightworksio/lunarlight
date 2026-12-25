// Punycode (RFC 3492), which writes a label in any script in the letters, digits and hyphens DNS
// takes, after `xn--`, as the Rust crate writes and reads it. Every sum is held below 2^32, as the
// crate's are: a stranger's label can name a code point or a place past any integer, and such a
// label is refused rather than read.

/** The parameters RFC 3492 (section 5) sets for IDNA. */
const BASE = 36;
const T_MIN = 1;
const T_MAX = 26;
const SKEW = 38;
const DAMP = 700;
const INITIAL_BIAS = 72;
const INITIAL_N = 128;

/** One past the most a sum may be, as the crate's sums are of 32 bits. */
const PAST = 2 ** 32;

/**
 * The code points `text` writes, or `undefined` where it writes none: a digit that is no digit, a
 * number past 32 bits, a code point that is none or is ASCII, or a number cut short.
 */
export function fromPunycode(text: string): number[] | undefined {
    const at = text.lastIndexOf('-');
    // Without a hyphen, `at` is -1: nothing is basic, and the whole is encoded.
    const basic = text.slice(0, Math.max(at, 0));
    const encoded = text.slice(at + 1);
    if (!/^[\u0000-\u007f]*$/u.test(basic)) {
        return undefined;
    }
    const output = Array.from(basic, (character) => Number(character.codePointAt(0)));
    let n = INITIAL_N;
    let i = 0;
    let bias = INITIAL_BIAS;
    let next = 0;
    while (next < encoded.length) {
        const old = i;
        const read = variable(encoded, next, i, bias);
        if (read === undefined) {
            return undefined;
        }
        [i, next] = read;
        const length = output.length + 1;
        bias = adapt(i - old, length, old === 0);
        n += Math.floor(i / length);
        i %= length;
        if (!scalar(n)) {
            return undefined;
        }
        output.splice(i, 0, n);
        i += 1;
    }
    return output;
}

/**
 * The generalized variable-length integer `encoded` writes from `from` on, added to `i`, and where
 * it ends; or `undefined` where a digit is no digit or a sum passes 32 bits.
 */
function variable(
    encoded: string,
    from: number,
    i: number,
    bias: number,
): readonly [number, number] | undefined {
    let value = i;
    let next = from;
    let weight = 1;
    for (let k = BASE; ; k += BASE) {
        const digit = digitOf(Number(encoded.codePointAt(next)));
        next += 1;
        if (digit === undefined) {
            return undefined;
        }
        value += digit * weight;
        // The weight passes 32 bits only after a digit has carried the value past them, as each
        // digit that goes on is at least the threshold the weight was last multiplied after, so
        // the value alone is held below 2^32, as the crate holds both.
        if (value >= PAST) {
            return undefined;
        }
        const t = threshold(k, bias);
        if (digit < t) {
            return [value, next];
        }
        weight *= BASE - t;
    }
}

/** Whether `n` is a Unicode scalar value: a code point, and no surrogate. */
function scalar(n: number): boolean {
    return n <= 0x10_ff_ff && (n < 0xd800 || n > 0xdfff);
}

/**
 * The code points `codes` written in Punycode, their ASCII first as it is, or `undefined` where a
 * count passes 32 bits.
 */
export function punycode(codes: readonly number[]): string | undefined {
    let output = codes
        .filter((code) => code < 0x80)
        .map((code) => String.fromCodePoint(code))
        .join('');
    const basic = output.length;
    if (basic > 0) {
        output += '-';
    }
    let n = INITIAL_N;
    let delta = 0;
    let bias = INITIAL_BIAS;
    let handled = basic;
    while (handled < codes.length) {
        const least = codes.reduce(
            (low, code) => (code >= n ? Math.min(low, code) : low),
            Number.POSITIVE_INFINITY,
        );
        delta += (least - n) * (handled + 1);
        n = least;
        // Past this, a code point adds at most one, and no text holds 2^32 of them.
        if (delta >= PAST) {
            return undefined;
        }
        for (const code of codes) {
            if (code < n) {
                delta += 1;
            } else if (code === n) {
                output += written(delta, bias);
                bias = adapt(delta, handled + 1, handled === basic);
                delta = 0;
                handled += 1;
            }
        }
        delta += 1;
        n += 1;
    }
    return output;
}

/** `delta` written as a generalized variable-length integer under `bias`. */
function written(delta: number, bias: number): string {
    let output = '';
    let q = delta;
    for (let k = BASE; ; k += BASE) {
        const t = threshold(k, bias);
        if (q < t) {
            return output + digitFor(q);
        }
        output += digitFor(t + ((q - t) % (BASE - t)));
        q = Math.floor((q - t) / (BASE - t));
    }
}

/** The threshold of the digit at `k`, held between `T_MIN` and `T_MAX`. */
export function threshold(k: number, bias: number): number {
    return Math.min(Math.max(k - bias, T_MIN), T_MAX);
}

/** The bias after a code point is written (RFC 3492, section 6.1). */
function adapt(delta: number, points: number, first: boolean): number {
    let scaled = Math.floor(delta / (first ? DAMP : 2));
    scaled += Math.floor(scaled / points);
    let k = 0;
    while (scaled > ((BASE - T_MIN) * T_MAX) >> 1) {
        scaled = Math.floor(scaled / (BASE - T_MIN));
        k += BASE;
    }
    return k + Math.floor(((BASE - T_MIN + 1) * scaled) / (scaled + SKEW));
}

/** The value of a digit: `a` to `z` in either case, then `0` to `9`. */
function digitOf(code: number): number | undefined {
    if (code >= 0x61 && code <= 0x7a) {
        return code - 0x61;
    }
    if (code >= 0x41 && code <= 0x5a) {
        return code - 0x41;
    }
    if (code >= 0x30 && code <= 0x39) {
        return code - 0x30 + 26;
    }
    return undefined;
}

/** The digit of a value below `BASE`, in lower case. */
function digitFor(value: number): string {
    return value < 26
        ? String.fromCodePoint(0x61 + value)
        : String.fromCodePoint(0x30 + value - 26);
}
