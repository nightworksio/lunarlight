// The number under a barcode, by GS1's General Specifications.

import { IdentError } from './error.ts';
import { compact, values } from './text.ts';

/** The lengths a GTIN has: GTIN-8, GTIN-12 (UPC-A), GTIN-13 (EAN-13) and GTIN-14. */
export const GTIN_LENGTHS: readonly number[] = [8, 12, 13, 14];

/**
 * The kinds of number GS1 keeps out of open trade, for a store or a company to give its own
 * items, and which therefore name no item outside it: GS1's Restricted Circulation Numbers. A
 * shop prints one on what it weighs or prices itself, and the same number is another item in the
 * next shop. `region` is within a region, as the GS1 Member Organisation there sets out: prefixes
 * `02` and `20` to `29`. `company` is within one company: prefix `04`, and a GTIN-8's `0` and `2`.
 */
export type Restricted = 'region' | 'company';

/** Every kind of restricted number, in the order the Rust crate declares them. */
export const RESTRICTED: readonly Restricted[] = ['region', 'company'];

/**
 * A GS1 Global Trade Item Number: the 8, 12, 13 or 14 digits under a trade item's barcode, its
 * last digit the check of the others. It is written as it was given, at its own length, without
 * the spaces and hyphens a label puts between its groups; two are the same item where their
 * `fourteen()` digits are the same.
 */
export class Gtin {
    /** Its digits, at the length it was given in. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * The GTIN `text` writes, its spaces, hyphens and dots left out. An {@link IdentError} says
     * why a text is none.
     */
    static read(text: string): Gtin {
        const digits = compact(text, 'gtin', 'digits');
        if (!GTIN_LENGTHS.includes(digits.length)) {
            throw new IdentError('gtin', 'length');
        }
        if (!holds(digits)) {
            throw new IdentError('gtin', 'check');
        }
        return new Gtin(digits);
    }

    /**
     * Its 14 digits, left-padded with zeros: the form GS1 keeps every GTIN in, in a database and
     * in a GS1 Digital Link, so that each item has one whatever the length on its label.
     */
    fourteen(): string {
        return this.text.padStart(14, '0');
    }

    /**
     * Whether GS1 keeps it out of open trade, and for whom: `undefined` for a number that may name
     * an item anywhere. The prefix is read from its 13 digits after a GTIN-14's indicator, as GS1's
     * tables of prefixes are written. A GTIN-8 written at a longer length, after five zeros, is that
     * GTIN-8, and is read by its own prefixes, which are not the GTIN-13's. A prefix GS1 has not yet
     * given out is read as open: which it has given out changes, and is not held here.
     */
    restricted(): Restricted | undefined {
        const thirteen = this.fourteen().slice(1);
        if (thirteen.startsWith('00000')) {
            return /^[02]/.test(thirteen.slice(5)) ? 'company' : undefined;
        }
        if (/^(02|2)/.test(thirteen)) {
            return 'region';
        }
        return thirteen.startsWith('04') ? 'company' : undefined;
    }

    /** Its digits, at the length it was given in. */
    toString(): string {
        return this.text;
    }
}

/**
 * Whether the last digit is the check of the others, by GS1's modulo 10: from the right, the check
 * digit weighs 1, the digit before it 3, the one before that 1, and so on, and the weighted sum is
 * a multiple of ten.
 */
function holds(digits: string): boolean {
    const [check, ...rest] = values(digits).reverse();
    // The digit before the check weighs 3, so the check is what takes the rest to a multiple of ten.
    const sum = rest.reduce((sum, digit, at) => sum + digit * (at % 2 === 0 ? 3 : 1), 0);
    return check === (10 - (sum % 10)) % 10;
}
