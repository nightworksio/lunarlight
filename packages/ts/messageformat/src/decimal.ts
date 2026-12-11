// A number exactly as it was given, so that 1.0 is not 1: its digits, where they are, and how many
// zeros are written before and after them. It rounds and is written as the decimals of ICU4X are,
// which the Rust engine uses, so that each language writes the same digits.
//
// Positions are powers of ten: 0 is the ones, -1 the tenths.
import { trimmedEnd } from '@nightworksio/lunarlight-bytes';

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

/** A position no number reaches: the bound of ICU4X's, which a number never comes near. */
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
        const number = Decimal.read(text.replaceAll('+', ''));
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
        const whole = digits.replace(/^-?0*/, '');
        number.#upper = Math.max(whole.length - 1, 0);
        number.#magnitude = number.#upper;
        number.#digits = Array.from(trimmedEnd(whole, '0'), Number);
        return number;
    }

    /**
     * The shortest number that is `number`, as Rust writes a float: without an exponent, and `-0`
     * for the zero below zero. Nothing for infinity and what is no number.
     */
    static float(number: number): Decimal | undefined {
        if (!Number.isFinite(number)) {
            return undefined;
        }
        // The fewest digits that are read back as the float, which are the digits nearest to it.
        const [mantissa = '', exponent = ''] = Math.abs(number).toExponential().split('e');
        const negative = number < 0 || Object.is(number, -0);
        const digits = trimmedEnd(mantissa.replace('.', ''), '0');
        const point = Number(exponent) + 1;
        let plain: string;
        if (digits === '') {
            plain = '0';
        } else if (point <= 0) {
            plain = `0.${'0'.repeat(-point)}${digits}`;
        } else if (point >= digits.length) {
            plain = digits + '0'.repeat(point - digits.length);
        } else {
            plain = `${digits.slice(0, point)}.${digits.slice(point)}`;
        }
        return Decimal.number((negative ? '-' : '') + plain);
    }

    /** A number as ICU4X reads one, with a sign, a point and an exponent, and with every zero that is written. */
    static read(given: string): Decimal | undefined {
        const number = new Decimal();
        let text = given;
        if (text.startsWith('-')) {
            number.sign = '-';
            text = text.slice(1);
        }
        const e = text.search(/[eE]/);
        const written = e < 0 ? text : text.slice(0, e);
        const exponent = e < 0 ? undefined : text.slice(e + 1);
        const dot = written.indexOf('.');
        const point = dot < 0 ? written.length : dot;
        const whole = written.slice(0, point);
        const fraction = written.slice(point + 1);
        if (whole.length > MOST + 1 || fraction.length > MOST + 1) {
            return undefined;
        }
        number.#upper = Math.max(whole.length - 1, 0);
        number.#lower = -fraction.length;
        const all = whole + fraction;
        const first = all.search(/[^0]/);
        if (first < 0) {
            return exponent === undefined ? number : undefined;
        }
        number.#digits = Array.from(trimmedEnd(all.slice(first), '0'), Number);
        number.#magnitude = whole.length - 1 - first;
        if (exponent !== undefined) {
            const power = Number(exponent);
            if (Math.abs(power) > MOST) {
                return undefined;
            }
            number.multiplyPow10(power);
            if (number.#magnitude > 0) {
                number.#upper = number.#magnitude;
            }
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

    multiplyPow10(delta: number): void {
        if (this.#upper + delta > MOST || this.#lower + delta < -MOST - 1) {
            // Past what ICU4X holds, the number is zero.
            this.#digits = [];
            this.#magnitude = 0;
            this.#upper = 0;
            this.#lower = 0;
            return;
        }
        if (delta > 0) {
            this.#upper += delta;
            this.#lower = Math.min(0, this.#lower + delta);
        } else if (delta < 0) {
            this.#lower += delta;
            this.#upper = Math.max(0, this.#upper + delta);
        }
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

    /** Writes zeros after the digits down to `position`. */
    padEnd(position: number): void {
        if (position <= 0) {
            this.#lower = Math.min(position, this.end());
        }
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
        const dot = written.indexOf('.');
        const power = dot < 0 ? 0 : written.length - dot - 1;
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
        return position > this.#magnitude ? 0 : (this.#digits[this.#magnitude - position] ?? 0);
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

    /** The digits that are kept at `position`, with zeros where there are none. */
    #kept(position: number): number[] {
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
        if (position > this.#magnitude) {
            // The position is above the first digit: the number is the increment there.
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
                if (this.#quarterUp(digits)) {
                    return;
                }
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
        for (; index >= 0 && at(index) >= 10; index--) {
            digits[index] = 0;
            if (index > 0) {
                digits[index - 1] = at(index - 1) + 1;
            }
        }
        if (index < 0) {
            this.#digits = [1];
            this.#magnitude++;
            this.#upper = Math.max(this.#upper, this.#magnitude);
            return;
        }
        this.#digits = trimmed(digits);
    }

    /**
     * Raises the last two of `digits` to the quarter above them, and says whether that is the
     * number: not where they carry into the digit before, as 0.80 does into 1.00.
     */
    #quarterUp(digits: number[]): boolean {
        if (digits.length === 1) {
            this.#digits = [2, 5];
            this.#magnitude++;
            this.#upper = Math.max(this.#upper, this.#magnitude);
            return true;
        }
        const last = digits.length - 1;
        const both = item(digits, last - 1, 0) * 10 + item(digits, last, 0);
        if (both < 75) {
            [digits[last - 1], digits[last]] = quarter(Math.floor(both / 25) + 1);
            this.#digits = trimmed(digits);
            return true;
        }
        [digits[last - 1], digits[last]] = [10, 0];
        return false;
    }

    /** Rounds toward zero. */
    #trunc(position: number, increment: number): void {
        this.#lower = Math.min(position, 0);
        this.#upper = Math.max(this.#upper, position - 1);
        if (this.#isRounded(position, increment)) {
            return;
        }
        if (position > this.#magnitude) {
            this.#digits = [];
            this.#magnitude = 0;
            return;
        }
        const digits = this.#kept(position);
        const last = digits.length - 1;
        const at = (index: number): number => item(digits, index, 0);
        if (increment === 2) {
            digits[last] = at(last) & 0xfe;
        } else if (increment === 5) {
            digits[last] = at(last) < 5 ? 0 : 5;
        } else if (increment === 25) {
            quarterDown(digits);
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

/** The digits without the zeros at their end. */
/** The two digits of `quarters` quarters of a hundred: 00, 25, 50 or 75. */
function quarter(quarters: number): [number, number] {
    const value = quarters * 25;
    return [Math.floor(value / 10), value % 10];
}

/** `digits` with their last two lowered to the quarter below them, or the one digit to zero. */
function quarterDown(digits: number[]): void {
    const last = digits.length - 1;
    if (last === 0) {
        digits[0] = 0;
        return;
    }
    const both = item(digits, last - 1, 0) * 10 + item(digits, last, 0);
    [digits[last - 1], digits[last]] = quarter(Math.floor(both / 25));
}

function trimmed(digits: number[]): number[] {
    let end = digits.length;
    while (end > 0 && digits[end - 1] === 0) {
        end--;
    }
    return digits.slice(0, end);
}
