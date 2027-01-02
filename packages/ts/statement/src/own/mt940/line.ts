// Reading a statement line, field 61. The field packs a movement into one line without separators:
// `2602050205C11,67NTRF150034222143//BANKREF`, which is a value date, an optional entry date, the
// direction, the amount, a transaction type, the customer's reference and after `//` the bank's. A
// second line may add supplementary details.

import type { Money } from '../../statement.ts';
import * as amount from '../amount.ts';
import * as date from '../date.ts';
import { directed } from '../money.ts';
import { Flaw } from '../refused.ts';
import { stated, trim } from '../text.ts';

/** The longest customer's reference: the SEPA end-to-end reference Dutch banks put there. */
const MOST_CUSTOMER_REFERENCE = 34;
const MOST_BANK_REFERENCE = 16;
const MOST_SUPPLEMENTARY = 34;

/** A statement line, read. */
export interface Line {
    readonly value: date.Day;
    readonly entry: date.Day | undefined;
    /** `C`, `D`, `RC` or `RD`. */
    readonly status: string;
    readonly amount: Money;
    readonly kind: string | undefined;
    readonly customer: string | undefined;
    readonly bank: string | undefined;
    readonly supplementary: string | undefined;
}

/** Why a line cannot be read: its shape, or the flaw of a value in it. */
export const SHAPE = 'shape';

/** What is left of a line, a character at a time. */
class Rest {
    text: string;

    constructor(text: string) {
        this.text = text;
    }

    /** Exactly `count` characters that are each `wanted`, taken off, or nothing taken. */
    exactly(count: number, wanted: (glyph: string) => boolean): string | undefined {
        const glyphs = Array.from(this.text).slice(0, count);
        if (glyphs.length !== count || !glyphs.every(wanted)) {
            return undefined;
        }
        const taken = glyphs.join('');
        this.text = this.text.slice(taken.length);
        return taken;
    }

    /** Up to `most` characters that are each `wanted`, taken off. */
    upTo(most: number, wanted: (glyph: string) => boolean): string {
        let taken = '';
        let count = 0;
        for (const glyph of this.text) {
            if (count === most || !wanted(glyph)) {
                break;
            }
            taken += glyph;
            count++;
        }
        this.text = this.text.slice(taken.length);
        return taken;
    }

    /** Whether the line goes on with `literal`, which is then taken off. */
    skip(literal: string): boolean {
        if (!this.text.startsWith(literal)) {
            return false;
        }
        this.text = this.text.slice(literal.length);
        return true;
    }
}

// A glyph is one character, so neither pattern needs to be anchored.
const digit = (glyph: string) => /\d/.test(glyph);
const capital = (glyph: string) => /[A-Z]/.test(glyph);

/** The status of the line and whether it is a debit: a reversal of a credit is one. */
function status(rest: Rest): [string, boolean] | undefined {
    const statuses: [string, boolean][] = [
        ['RC', true],
        ['RD', false],
        ['C', false],
        ['D', true],
    ];
    return statuses.find(([status]) => rest.skip(status));
}

/** The transaction type, a capital and three capitals, digits or spaces, where it is there. */
function kind(rest: Rest): string | undefined {
    const ahead = new Rest(rest.text);
    if (ahead.exactly(1, capital) === undefined) {
        return undefined;
    }
    if (
        ahead.exactly(3, (glyph) => capital(glyph) || digit(glyph) || glyph === ' ') === undefined
    ) {
        return undefined;
    }
    return rest.exactly(4, () => true);
}

/** The line `content` writes, its amount in `currency` and its years around `around`. */
export function parse(
    content: string,
    currency: string,
    around: number,
): Line | Flaw | typeof SHAPE {
    const rest = new Rest(trim(content));
    const valueDigits = rest.exactly(6, digit);
    if (valueDigits === undefined) {
        return SHAPE;
    }
    const entryDigits = rest.exactly(4, digit);
    const direction = status(rest);
    if (direction === undefined) {
        return SHAPE;
    }
    // The funds code: the third letter of the currency, where the bank repeats it.
    rest.exactly(1, capital);
    const whole = rest.upTo(Infinity, digit);
    const fraction = rest.skip(',') ? rest.upTo(3, digit) : '';
    if (whole === '') {
        return SHAPE;
    }
    const type = kind(rest);
    const customer = rest.upTo(MOST_CUSTOMER_REFERENCE, (glyph) => glyph !== '/' && glyph !== '\n');
    const bank = rest.skip('//') ? rest.upTo(MOST_BANK_REFERENCE, (glyph) => glyph !== '\n') : '';
    const supplementary = rest.skip('\n')
        ? rest.upTo(MOST_SUPPLEMENTARY, (glyph) => glyph !== '\n')
        : '';
    if (rest.text !== '') {
        return SHAPE;
    }
    const value = date.swift(valueDigits, around);
    if (value instanceof Flaw) {
        return value;
    }
    const entry = entryDigits === undefined ? undefined : entryDate(entryDigits, value);
    if (entry instanceof Flaw) {
        return entry;
    }
    const read = amount.swift(`${whole},${fraction}`, currency);
    if (read instanceof Flaw) {
        return read;
    }
    return {
        value,
        entry,
        status: direction[0],
        amount: directed(read, direction[1]),
        kind: type === undefined ? undefined : stated(type),
        customer: stated(customer),
        bank: stated(bank),
        supplementary: stated(supplementary),
    };
}

/** The entry date `MMDD`, four digits, in the year that puts it nearest its value date. */
function entryDate(digits: string, value: date.Day): date.Day | Flaw {
    const [month, day] = [Number(digits.slice(0, 2)), Number(digits.slice(2))];
    const [year, valueMonth] = date.parts(value);
    return date.day(year + date.entryYearOffset(month, valueMonth), month, day);
}
