// An International Bank Account Number, by ISO 13616.

import { IdentError } from './error.ts';
import { compact, mod97 } from './text.ts';

/**
 * The length of an IBAN in each country that has one, by the country's code of ISO 3166-1: SWIFT's
 * IBAN Registry, release 101. SWIFT keeps the registry for ISO 13616, and a code it does not list
 * has no IBAN.
 */
export const IBAN_LENGTHS: readonly (readonly [string, number])[] = [
    ['AD', 24],
    ['AE', 23],
    ['AL', 28],
    ['AT', 20],
    ['AZ', 28],
    ['BA', 20],
    ['BE', 16],
    ['BG', 22],
    ['BH', 22],
    ['BI', 27],
    ['BR', 29],
    ['BY', 28],
    ['CH', 21],
    ['CR', 22],
    ['CY', 28],
    ['CZ', 24],
    ['DE', 22],
    ['DJ', 27],
    ['DK', 18],
    ['DO', 28],
    ['EE', 20],
    ['EG', 29],
    ['ES', 24],
    ['FI', 18],
    ['FK', 18],
    ['FO', 18],
    ['FR', 27],
    ['GB', 22],
    ['GE', 22],
    ['GI', 23],
    ['GL', 18],
    ['GR', 27],
    ['GT', 28],
    ['HN', 28],
    ['HR', 21],
    ['HU', 28],
    ['IE', 22],
    ['IL', 23],
    ['IQ', 23],
    ['IS', 26],
    ['IT', 27],
    ['JO', 30],
    ['KW', 30],
    ['KZ', 20],
    ['LB', 28],
    ['LC', 32],
    ['LI', 21],
    ['LT', 20],
    ['LU', 20],
    ['LV', 21],
    ['LY', 25],
    ['MC', 27],
    ['MD', 24],
    ['ME', 22],
    ['MK', 19],
    ['MN', 20],
    ['MR', 27],
    ['MT', 31],
    ['MU', 30],
    ['NI', 28],
    ['NL', 18],
    ['NO', 15],
    ['OM', 23],
    ['PK', 24],
    ['PL', 28],
    ['PS', 29],
    ['PT', 25],
    ['QA', 29],
    ['RO', 24],
    ['RS', 22],
    ['RU', 33],
    ['SA', 24],
    ['SC', 31],
    ['SD', 18],
    ['SE', 24],
    ['SI', 19],
    ['SK', 24],
    ['SM', 27],
    ['SO', 23],
    ['ST', 25],
    ['SV', 28],
    ['TL', 23],
    ['TN', 24],
    ['TR', 26],
    ['UA', 29],
    ['VA', 22],
    ['VG', 24],
    ['XK', 20],
    ['YE', 30],
];

const LENGTHS: ReadonlyMap<string, number> = new Map(IBAN_LENGTHS);

/**
 * An International Bank Account Number: a country's code, two check digits and the account in
 * that country's own form, its BBAN. It is written in the electronic form ISO 13616 gives it, in
 * capitals and without spaces, which is what a payment file and a bank's API take; `printed()`
 * writes the form a person reads, in groups of four.
 *
 * What is checked is what every IBAN holds to: a country the IBAN Registry lists, the length the
 * registry gives that country, digits for the check, and ISO 7064's MOD 97-10 over the whole. The
 * BBAN's own structure and a country's own check of its account numbers are not: MOD 97-10
 * already finds nearly every mistyped character, and two characters swapped.
 */
export class Iban {
    /** Its electronic form. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * The IBAN `text` writes, in either case, its spaces, hyphens and dots left out. An
     * {@link IdentError} says why a text is none.
     */
    static read(text: string): Iban {
        const kept = compact(text, 'iban', 'alphanumeric');
        if (kept.length < 4) {
            throw new IdentError('iban', 'length');
        }
        const country = kept.slice(0, 2);
        const check = kept.slice(2, 4);
        if (!/^[A-Z]{2}$/.test(country)) {
            throw new IdentError('iban', 'form');
        }
        const length = LENGTHS.get(country);
        if (length === undefined) {
            throw new IdentError('iban', 'country');
        }
        if (kept.length !== length) {
            throw new IdentError('iban', 'length');
        }
        if (!/^[0-9]{2}$/.test(check)) {
            throw new IdentError('iban', 'form');
        }
        // MOD 97-10 gives check digits from 02 to 98. 00, 01 and 99 pass the sum where 97, 98 and
        // 02 do, and are never given out.
        if (check === '00' || check === '01' || check === '99') {
            throw new IdentError('iban', 'check');
        }
        // The country and its check moved to the end, and what is left modulo 97 is 1.
        if (mod97(kept.slice(4) + kept.slice(0, 4)) !== 1) {
            throw new IdentError('iban', 'check');
        }
        return new Iban(kept);
    }

    /** Its country's code, as ISO 3166-1 writes it: `GR` for Greece. */
    get country(): string {
        return this.text.slice(0, 2);
    }

    /** The account in its country's own form, after the check digits. */
    get bban(): string {
        return this.text.slice(4);
    }

    /** The form a person reads, in groups of four: `NL91 ABNA 0417 1643 00`. */
    printed(): string {
        return this.text.replace(/(.{4})(?!$)/g, '$1 ');
    }

    /** Its electronic form. */
    toString(): string {
        return this.text;
    }
}
