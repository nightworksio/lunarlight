// The number of the Dutch Chamber of Commerce.

import { IdentError } from './error.ts';
import { compact } from './text.ts';

/**
 * The number of the Dutch Chamber of Commerce: the eight digits the Kamer van Koophandel gives a
 * business it registers, which a Dutch invoice, website and letter must show.
 *
 * Eight digits are all it holds to. The numbers once held to an 11-test, and the ones the chamber
 * gives out now do not: a test that refuses them refuses real businesses. A leading zero is a
 * digit of its own, as the numbers once began with the code of the chamber that gave them, and is
 * kept; a number a spreadsheet wrote without it is seven digits, and refused rather than guessed
 * at.
 */
export class Kvk {
    /** Its eight digits. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * The number `text` writes, its spaces, hyphens and dots left out. An {@link IdentError} says
     * why a text is none.
     */
    static read(text: string): Kvk {
        const digits = compact(text, 'kvk', 'digits');
        if (digits.length !== 8) {
            throw new IdentError('kvk', 'length');
        }
        return new Kvk(digits);
    }

    /** Its eight digits. */
    toString(): string {
        return this.text;
    }
}
