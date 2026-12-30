// A number exactly as it was given, so that 1.0 is not 1: its digits, where they are, and how many
// zeros are written before and after them. It rounds and is written as the decimals of ICU4X are,
// which the Rust engine uses, so that each language writes the same digits.
//
// Positions are powers of ten: 0 is the ones, -1 the tenths.
import { trimmedEnd } from '@nightworksio/lunarlight-shared';

import { item } from './chars.ts';

export type Mode =
    | 'halfExpand'
    | 'halfTrunc'
    | 'halfEven'
    | 'expand'
    | 'trunc'
    | 'ceil'
    | 'floor'
    | 'halfCeil'
    | 'halfFloor';

/** How a sign is shown: `auto`, `always`, `exceptZero`, `negative` or `never`. */
export type SignDisplay = 'auto' | 'always' | 'exceptZero' | 'negative' | 'never';

/**
 * How many digits may be before the decimal point, and how many after it, when the number is
 * written without an exponent. Every float is within it.
 */
export const DIGITS = 400;

/** The highest position ICU4X holds, in 16 bits. */
const MOST = 32767;

/** The largest 128-bit signed integer, which the Rust engine adds numbers in. */
const I128 = (1n << 127n) - 1n;

const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][-+]?\d+)?$/;

/** -1, 0 or 1, as `a` is below, at or above `b`. */
function compare(a: number, b: number): number {
    return Math.sign(a - b);
}

export class Decimal {
    /** The digits, the first the most significant, without zeros at either end. */
    #digits: number[] = [];
    /** The position of the first digit. */
    #magnitude = 0;
    /** The position of the first digit that is written, which may be a zero. */
    #upper = 0;
    /** The position of the last digit that is written, which may be a zero. */
    #lower = 0;
    /** `-` or `+` where one is written. */
    sign = '';

    /**
     * A number as MF2 writes it, such as `-1.5` or `1e6`, and not `01`, `.5` or `+1`. Nothing for
     * another text, and for a number with too many digits.
     */
    static number(text: string): Decimal | undefined {
        if (!Decimal.isNumber(text)) {
            return undefined;
        }
        const number = Decimal.read(text);
        if (number === undefined) {
            return undefined;
        }
        // `0.42e1` is 4.2, and not 04.2.
        number.#upper = Math.max(number.#magnitude, 0);
        if (number.#lower < -DIGITS || number.#upper >= DIGITS) {
            return undefined;
        }
        return number;
    }

    /** Whether `text` is a number as MF2 writes it. */
    static isNumber(text: string): boolean {
        return NUMBER.test(text);
    }

    /**
     * A whole number, written in decimal with or without a `-` and with no zero before it, as
     * `toString` writes a whole number. It is read as `read` reads it, with no bound on its digits,
     * as every caller has a bound of its own.
     */
    static integer(digits: string): Decimal {
        const number = new Decimal();
        if (digits.startsWith('-')) {
            number.sign = '-';
        }
        const whole = digits.slice(number.sign.length);
        number.#upper = whole.length - 1;
        number.#magnitude = number.#upper;
        number.#digits = Array.from(trimmedEnd(whole, '0'), Number);
        return number;
    }

    /**
     * The shortest number that is `number`, as Rust writes a float, and `-0` for the zero below
     * zero. Nothing for infinity and what is no number, which are written as no number is.
     */
    static float(number: number): Decimal | undefined {
        // JavaScript writes the fewest digits that are read back as the float, as Rust does, though
        // with an exponent where the float is very large or very small, which a number may have.
        return Decimal.number(Object.is(number, -0) ? '-0' : String(number));
    }

    /** A number as ICU4X reads one, with a sign, a point and an exponent, and with every zero that is written. */
    static read(given: string): Decimal | undefined {
        const number = new Decimal();
        let text = given;
        if (text.startsWith('-')) {
            number.sign = '-';
            text = text.slice(1);
        }
        // An exponent may have a `+`, which `Number` reads.
        const [written, exponent] = text.split(/[eE]/) as [string, string?];
        const [whole, fraction = ''] = written.split('.') as [string, string?];
        // ICU4X holds a position in 16 bits, so more digits after the point are no number. More
        // before it are too many for a message whatever its exponent is.
        if (fraction.length > MOST + 1) {
            return undefined;
        }
        // The zeros written before the digits are `number`'s to set, which reads the number.
        number.#lower = -fraction.length;
        const all = whole + fraction;
        const first = all.search(/[^0]/);
        if (first < 0) {
            // ICU4X reads a zero without its exponent.
            return number;
        }
        number.#digits = Array.from(trimmedEnd(all.slice(first), '0'), Number);
        number.#magnitude = whole.length - 1 - first;
        if (exponent !== undefined) {
            const power = Number(exponent);
            // A power, and the last zero that is written, past the 16 bits ICU4X holds them in make
            // it no number.
            if (power > MOST || number.#lower + power < -MOST - 1) {
                return undefined;
            }
            number.multiplyPow10(power);
            const end = number.end();
            if (end < 0) {
                number.#lower = end;
            }
        }
        return number;
    }

    /** A copy, which changes apart from this one. */
    copy(): Decimal {
        const copy = new Decimal();
        copy.#digits = [...this.#digits];
        copy.#magnitude = this.#magnitude;
        copy.#upper = this.#upper;
        copy.#lower = this.#lower;
        copy.sign = this.sign;
        return copy;
    }

    isZero(): boolean {
        return this.#digits.length === 0;
    }

    /** The position of the first digit that is not zero, and 0 for zero. */
    start(): number {
        return this.#magnitude;
    }

    /** The position of the last digit that is not zero, and 0 for zero. */
    end(): number {
        return this.#digits.length === 0 ? 0 : this.#magnitude - this.#digits.length + 1;
    }

    /** Moves the number by `delta` places, which `read` holds within what ICU4X holds. */
    multiplyPow10(delta: number): void {
        // The zeros that are written move with the digits, and the ones are always written.
        this.#upper = Math.max(0, this.#upper + delta);
        this.#lower = Math.min(0, this.#lower + delta);
        if (this.#digits.length > 0) {
            this.#magnitude += delta;
        }
    }

    /** Leaves out the zeros after the digits. */
    trimEnd(): void {
        this.#lower = Math.min(0, this.end());
    }

    /** Leaves out the zeros after the point of a whole number. */
    trimEndIfInteger(): void {
        if (this.end() >= 0) {
            this.#lower = 0;
        }
    }

    /** Writes zeros before the digits up to the one before `position`. */
    padStart(position: number): void {
        if (position > 0) {
            this.#upper = Math.max(position - 1, this.#magnitude);
        }
    }

    /** Writes zeros after the digits down to `position`, after `trimEnd` has left them out. */
    padEnd(position: number): void {
        this.#lower = Math.min(position, this.#lower);
    }

    /** The number without the zeros that change nothing. */
    shortest(): string {
        const number = this.copy();
        number.trimEnd();
        return number.toString();
    }

    /** The whole number nearest to this one. A half is rounded away from zero. */
    rounded(): Decimal {
        const number = this.copy();
        number.round(0, 'halfExpand', 1);
        return number;
    }

    /**
     * This number and `other`, when it has no more digits than can be added: those of a 128-bit
     * integer, which the Rust engine adds them as.
     */
    plus(other: number): Decimal | undefined {
        const written = this.toString();
        // As many digits as are written after the point.
        const power = -this.#lower;
        // The other number is shifted by a power of ten, which a 128-bit integer holds to 10^38.
        if (power > 38) {
            return undefined;
        }
        const one = BigInt(written.replace('.', ''));
        const two = BigInt(other) * 10n ** BigInt(power);
        const sum = one + two;
        if ([one, two, sum].some((each) => each > I128 || each < -I128 - 1n)) {
            return undefined;
        }
        const number = Decimal.integer(sum.toString());
        number.multiplyPow10(-power);
        return number;
    }

    /** Rounds to `position`, by `mode`, to a multiple of `increment`: 1, 2, 5 or 25. */
    round(position: number, given: Mode, increment: number): void {
        const negative = this.sign === '-';
        const mode = Decimal.#plain(given, negative);
        let expand: boolean;
        if (mode === 'expand') {
            expand = true;
        } else if (mode === 'trunc') {
            expand = false;
        } else if (mode === 'halfExpand') {
            expand = this.#half(position, increment) !== -1;
        } else if (mode === 'halfTrunc') {
            expand = this.#half(position, increment) === 1;
        } else {
            const half = this.#half(position, increment);
            expand = half === 1 || (half === 0 && this.#even(position, increment));
        }
        if (expand) {
            this.#expand(position, increment);
        } else {
            this.#trunc(position, increment);
        }
    }

    /** The mode that rounds the same away from zero or toward it, for a number of this sign. */
    static #plain(mode: Mode, negative: boolean): Mode {
        switch (mode) {
            case 'ceil':
                return negative ? 'trunc' : 'expand';
            case 'floor':
                return negative ? 'expand' : 'trunc';
            case 'halfCeil':
                return negative ? 'halfTrunc' : 'halfExpand';
            case 'halfFloor':
                return negative ? 'halfExpand' : 'halfTrunc';
            default:
                return mode;
        }
    }

    /** Whether a number exactly half way rounds away from zero to keep the result even. */
    #even(position: number, increment: number): boolean {
        const digit = this.#digit(position);
        const both = this.#digit(position + 1) * 10 + digit;
        switch (increment) {
            case 1:
                return (digit & 1) === 1;
            case 2:
                // The multiples in the even places of the range: 0, 4, 8, 12 and so on.
                return ((both >> 1) & 1) === 1;
            case 5:
                // 7.5 goes to 10, and 2.5 to 0.
                return digit === 7;
            default:
                // 37.5 goes to 50 and 87.5 to 100, and 12.5 to 0 and 62.5 to 50.
                return both === 37 || both === 87;
        }
    }

    /** The digit at `position`. */
    #digit(position: number): number {
        return this.#digits[this.#magnitude - position] ?? 0;
    }

    /** Whether what is after the digit at `position` is below half of 1 there (-1), half (0) or above it (1). */
    #halfAtNext(position: number): number {
        const next = this.#digit(position - 1);
        if (next !== 5) {
            return compare(next, 5);
        }
        return compare(position - 1, this.end());
    }

    /** Whether the number is below half an increment past its multiple at `position` (-1), at it (0) or above it (1). */
    #half(position: number, increment: number): number {
        const digit = this.#digit(position);
        switch (increment) {
            case 1:
                return this.#halfAtNext(position);
            case 2:
                return (digit & 1) === 1 ? compare(position, this.end()) : -1;
            case 5: {
                const compared = compare(digit % 5, 2);
                return compared === 0 ? this.#halfAtNext(position) : compared;
            }
            default: {
                const compared = compare((this.#digit(position + 1) * 10 + digit) % 25, 12);
                return compared === 0 ? this.#halfAtNext(position) : compared;
            }
        }
    }

    /** Whether the number is a multiple of the increment at `position` already. */
    #isRounded(position: number, increment: number): boolean {
        if (this.#digits.length === 0) {
            return true;
        }
        const end = this.end();
        if (increment === 1) {
            return position <= end;
        }
        if (position > end) {
            return false;
        }
        if (increment === 25) {
            if (position < end) {
                return position + 1 < end || this.#digit(position + 1) === 5;
            }
            const both = this.#digit(position + 1) * 10 + this.#digit(position);
            return both === 25 || both === 75;
        }
        return (
            position < end ||
            (increment === 2 ? (this.#digit(position) & 1) === 0 : this.#digit(position) === 5)
        );
    }

    /** The digits that are kept at `position`, with zeros where there are none, and none above the first. */
    #kept(position: number): number[] {
        // A length below zero is none.
        const kept = this.#magnitude - position + 1;
        return Array.from({ length: kept }, (_, at) => this.#digits[at] ?? 0);
    }

    /** Rounds away from zero. */
    #expand(position: number, increment: number): void {
        this.#lower = Math.min(position, 0);
        this.#upper = Math.max(this.#upper, position - 1);
        if (this.#isRounded(position, increment)) {
            return;
        }
        if (position > this.#magnitude || (increment === 25 && position === this.#magnitude)) {
            // The position is above the first digit, or a quarter is asked of the first digit
            // alone: the number is the increment there.
            this.#digits = increment === 25 ? [2, 5] : [increment];
            this.#magnitude = increment === 25 ? position + 1 : position;
            this.#upper = Math.max(this.#upper, this.#magnitude);
            return;
        }
        const digits = this.#kept(position);
        let last = digits.length - 1;
        const at = (index: number): number => item(digits, index, 0);
        switch (increment) {
            case 2:
                digits[last] = (at(last) + 2) & 0xfe;
                break;
            case 5:
                digits[last] = at(last) < 5 ? 5 : 10;
                break;
            case 25:
                // 100 carries into the digit before.
                digits.splice(-2, 2, ...quarter(quarters(digits) + 1));
                last--;
                break;
            default:
                digits[last] = at(last) + 1;
                break;
        }
        this.#carry(digits, last);
    }

    /**
     * Carries the digit raised at `last` into those before it, as 199 + 1 is 200, and keeps the
     * digits that are left.
     */
    #carry(digits: number[], last: number): void {
        const at = (index: number): number => item(digits, index, 0);
        let index = last;
        while (at(index) >= 10) {
            digits[index] = 0;
            index--;
            if (index < 0) {
                this.#digits = [1];
                this.#magnitude++;
                this.#upper = Math.max(this.#upper, this.#magnitude);
                return;
            }
            digits[index] = at(index) + 1;
        }
        this.#digits = trimmed(digits);
    }

    /** Rounds toward zero. */
    #trunc(position: number, increment: number): void {
        this.#lower = Math.min(position, 0);
        this.#upper = Math.max(this.#upper, position - 1);
        // Above the first digit none is kept, and the number is zero. A number that is a multiple
        // of the increment already keeps each of its digits.
        const digits = this.#kept(position);
        const last = item(digits, digits.length - 1, 0);
        if (increment === 2) {
            digits.splice(-1, 1, last & 0xfe);
        } else if (increment === 5) {
            digits.splice(-1, 1, last < 5 ? 0 : 5);
        } else if (increment === 25) {
            // One digit alone is below a quarter, and so two zeros.
            digits.splice(-2, 2, ...quarter(quarters(digits)));
        }
        this.#digits = trimmed(digits);
        if (this.#digits.length === 0) {
            this.#magnitude = 0;
        }
    }

    /** Shows the sign as `display` asks. */
    signDisplay(display: SignDisplay): void {
        const negative = this.sign === '-';
        const zero = this.#digits.length === 0;
        switch (display) {
            case 'always':
                this.sign = negative ? '-' : '+';
                break;
            case 'never':
                this.sign = '';
                break;
            case 'exceptZero':
                if (zero) {
                    this.sign = '';
                } else {
                    this.sign = negative ? '-' : '+';
                }
                break;
            case 'negative':
                this.sign = negative && !zero ? '-' : '';
                break;
            default:
                this.sign = negative ? '-' : '';
        }
    }

    /** The number as ICU4X writes it, with each zero that is written, and a point before the tenths. */
    toString(): string {
        let written = this.sign;
        for (let position = this.#upper; position >= this.#lower; position--) {
            written += (position === -1 ? '.' : '') + String(this.#digit(position));
        }
        return written;
    }
}

/** How many whole quarters of a hundred the last two of `digits` are, or the one of them. */
function quarters(digits: readonly number[]): number {
    const last = digits.length - 1;
    return Math.floor((item(digits, last - 1, 0) * 10 + item(digits, last, 0)) / 25);
}

/** The two digits of `quarters` quarters of a hundred: 00, 25, 50 or 75, and 100 as ten and zero. */
function quarter(quarters: number): [number, number] {
    const value = quarters * 25;
    return [Math.floor(value / 10), value % 10];
}

/** The digits without the zeros at their end. */
function trimmed(digits: number[]): number[] {
    let end = digits.length;
    while (digits[end - 1] === 0) {
        end--;
    }
    return digits.slice(0, end);
}
