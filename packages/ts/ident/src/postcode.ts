// A Dutch postcode.

import { IdentError } from './error.ts';
import { capitals, compact, digits } from './text.ts';

/** The pairs of letters the Dutch post never gives a postcode, for what they stood for in the Second World War. */
export const POSTCODE_UNISSUED: readonly string[] = ['SA', 'SD', 'SS'];

/**
 * A Dutch postcode: four digits, the first of them not a zero, and two capitals. It is written as
 * the Dutch post writes one, with one space between its digits and its letters, `2601 DC`. Whether
 * a code is one the post has given out, and to which street, only its register says.
 */
export class Postcode {
    /** Its digits, a space and its letters. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /**
     * The postcode `text` writes, in either case, its spaces, hyphens and dots left out. An
     * {@link IdentError} says why a text is none.
     */
    static read(text: string): Postcode {
        const kept = compact(text, 'postcode', 'alphanumeric');
        if (kept.length !== 6) {
            throw new IdentError('postcode', 'length');
        }
        const number = kept.slice(0, 4);
        const letters = kept.slice(4);
        if (!digits(number) || !capitals(letters)) {
            throw new IdentError('postcode', 'form');
        }
        if (number.startsWith('0') || POSTCODE_UNISSUED.includes(letters)) {
            throw new IdentError('postcode', 'unissued');
        }
        return new Postcode(`${number} ${letters}`);
    }

    /** Its four digits. */
    get digits(): string {
        return this.text.slice(0, 4);
    }

    /** Its two letters. */
    get letters(): string {
        return this.text.slice(5);
    }

    /** Its digits, a space and its letters. */
    toString(): string {
        return this.text;
    }
}
