// A JSON number as the decimal it is written as, compared and divided exactly, as the Rust crate
// works it out.
//
// JSON Schema compares numbers as numbers: `1.0` is an integer, `0.3` is a multiple of `0.1`, and
// `1e400` is greater than `1e399`. A double gets the second wrong and cannot hold the third, and
// two languages that each read through one agree only where the double is exact. So a number is
// read as its digits and the power of ten they are scaled by, and every answer is worked out on
// those.

import { isDigit } from '@nightworksio/lunarlight-shared';

/**
 * The furthest an exponent is read: an exponent past it is held there. Two numbers that both pass
 * it compare by their digits alone, which no schema written for a real value ever asks of them, and
 * every sum of an exponent and a count of digits stays within what a double holds exactly.
 */
const MOST_EXPONENT = 1_000_000_000_000_000;

/**
 * The most significant digits a `multipleOf` is divided by: what the Rust crate works a remainder
 * out within, exactly, in 128 bits.
 */
export const MOST_DIVISOR_DIGITS = 18;

/**
 * A number: its digits times ten to its exponent, negative or not.
 *
 * The digits have no zero before the first or after the last, so each number is written one way:
 * zero has none, and is never negative.
 */
export class Decimal {
    readonly #negative: boolean;
    /** The significant digits, as text. */
    readonly #digits: string;
    readonly #exponent: number;

    private constructor(negative: boolean, digits: string, exponent: number) {
        this.#negative = negative;
        this.#digits = digits;
        this.#exponent = exponent;
    }

    /**
     * The number `text` writes, as JSON writes one: a sign, digits, a fraction and an exponent.
     * Nothing for a text with no digit.
     */
    static read(text: string): Decimal | undefined {
        let at = 0;
        // Past the end it is not a number, and so no character.
        const code = (): number => Number(text.codePointAt(at));
        const digitsFrom = (): string => {
            const start = at;
            while (isDigit(code())) {
                at += 1;
            }
            return text.slice(start, at);
        };
        const negative = code() === 0x2d;
        if (negative) {
            at += 1;
        }
        const whole = digitsFrom();
        let fraction = '';
        if (code() === 0x2e) {
            at += 1;
            fraction = digitsFrom();
        }
        if (whole === '' && fraction === '') {
            return undefined;
        }
        let exponent = 0;
        if (code() === 0x65 || code() === 0x45) {
            at += 1;
            const below = code() === 0x2d;
            if (below) {
                at += 1;
            }
            if (code() === 0x2b) {
                at += 1;
            }
            for (let digit = code(); isDigit(digit); digit = code()) {
                exponent = Math.min(exponent * 10 + (digit - 0x30), MOST_EXPONENT);
                at += 1;
            }
            if (below) {
                exponent = -exponent;
            }
        }
        return Decimal.#made(negative, whole + fraction, exponent - fraction.length);
    }

    /**
     * `digits` times ten to the `exponent`, written the one way. The zeros are counted a digit at a
     * time, as a pattern that looks for them could take time for each digit at each digit.
     */
    static #made(negative: boolean, digits: string, exponent: number): Decimal {
        let first = 0;
        // Past the end there is no character, and so no zero.
        while (Number(digits.codePointAt(first)) === 0x30) {
            first += 1;
        }
        let last = digits.length;
        while (last > first && Number(digits.codePointAt(last - 1)) === 0x30) {
            last -= 1;
        }
        if (first === last) {
            return Decimal.zero();
        }
        const scaled = exponent + (digits.length - last);
        return new Decimal(
            negative,
            digits.slice(first, last),
            Math.min(Math.max(scaled, -MOST_EXPONENT), MOST_EXPONENT),
        );
    }

    /**
     * The number `written`, which a JSON reader read as one, so that it has a digit.
     *
     * @throws {RangeError} where it has none, which is a fault of the caller
     */
    static written(written: string): Decimal {
        const number = Decimal.read(written);
        if (number === undefined) {
            throw new RangeError(`${JSON.stringify(written)} writes no number`);
        }
        return number;
    }

    /** Zero. */
    static zero(): Decimal {
        return new Decimal(false, '', 0);
    }

    /** Whether it is zero. */
    isZero(): boolean {
        return this.#digits === '';
    }

    /** Whether it is below zero. */
    isNegative(): boolean {
        return this.#negative;
    }

    /** Whether it is a whole number: `1.0` and `1e3` are, as JSON Schema reads them. */
    isInteger(): boolean {
        return this.isZero() || this.#exponent >= 0;
    }

    /** How many significant digits it has. */
    precision(): number {
        return this.#digits.length;
    }

    /**
     * The work of comparing it or dividing it: its significant digits, each of which either reads,
     * and one for zero, which has none.
     */
    cost(): number {
        return Math.max(this.#digits.length, 1);
    }

    /**
     * The whole number it is, where it is one and not below zero: what a length or a count is
     * compared with. Past twenty digits it is held at the largest number, as the Rust crate holds
     * it at its largest, which no count reaches.
     */
    count(): number | undefined {
        if (this.#negative || !this.isInteger()) {
            return undefined;
        }
        if (this.#lead() > 20) {
            return Number.MAX_VALUE;
        }
        // Zero has no digit, and the empty text is the number 0.
        return Number(this.#digits.padEnd(this.#digits.length + this.#exponent, '0'));
    }

    /** Where its first digit stands: one past the power of ten of it. */
    #lead(): number {
        return this.#digits.length + this.#exponent;
    }

    /** How it compares with `other`, as numbers: below zero where it is less. */
    compare(other: Decimal): number {
        const sign = (number: Decimal): number => {
            if (number.isZero()) {
                return 0;
            }
            return number.#negative ? -1 : 1;
        };
        const signs = sign(this) - sign(other);
        if (signs !== 0) {
            return Math.sign(signs);
        }
        let larger = Math.sign(this.#lead() - other.#lead());
        if (larger === 0) {
            // With the same lead, the order of the digits as text is the order of the numbers.
            const [mine, theirs] = [this.#digits, other.#digits];
            larger = Number(mine > theirs) - Number(mine < theirs);
        }
        // Turned as `0 - larger`, so that two equal numbers below zero compare as 0 and not -0.
        return this.#negative ? 0 - larger : larger;
    }

    /**
     * Whether it is `divisor` times a whole number. `divisor` is above zero and has at most
     * {@link MOST_DIVISOR_DIGITS} significant digits.
     *
     * With this as `a` times ten to the `p`, and `divisor` as `b` times ten to the `q`, each with
     * no zero after its last digit: where `p` is below `q`, `a` would have to end in a zero to be
     * divided, and does not; otherwise it is whether `b` divides `a` times ten to the `p - q`,
     * which is the remainder of `a` by `b` times that power's, each worked out modulo `b`.
     */
    isMultipleOf(divisor: Decimal): boolean {
        if (this.isZero()) {
            return true;
        }
        if (this.#exponent < divisor.#exponent) {
            return false;
        }
        // Zero has no digit, and the empty text is the number 0.
        const by = BigInt(divisor.#digits);
        if (by === 0n) {
            return false;
        }
        let left = 0n;
        for (const digit of this.#digits) {
            // The remainder so far with the next digit written after it.
            left = BigInt(String(left) + digit) % by;
        }
        let power = 1n % by;
        let base = 10n % by;
        let times = BigInt(this.#exponent - divisor.#exponent);
        while (times > 0n) {
            if (times % 2n === 1n) {
                power = (power * base) % by;
            }
            base = (base * base) % by;
            times /= 2n;
        }
        return (left * power) % by === 0n;
    }
}
