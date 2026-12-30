// What a text is written with: white space, letters, digits and marks.

import { isWhite } from '@nightworksio/lunarlight-shared';

/** ASCII's small letters, its capitals and its digits, each as the grammars here name them. */
export const LOWER = 'abcdefghijklmnopqrstuvwxyz';
export const UPPER = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
export const DIGITS = '0123456789';
export const LETTERS: string = LOWER + UPPER;
export const ALNUM: string = LETTERS + DIGITS;

/**
 * A letter of any script, a character with Unicode's `Alphabetic` property, as Rust's
 * `char::is_alphabetic` says, and a letter or a digit, one of the general category `N` too, as its
 * `char::is_alphanumeric` says. Each is asked of one character.
 */
const LETTER = /\p{Alphabetic}/u;
const LETTER_OR_DIGIT = /[\p{Alphabetic}\p{N}]/u;

/** Whether `character`, one character, is a letter of any script. */
export function isLetter(character: string): boolean {
    return LETTER.test(character);
}

/** Whether `character`, one character, is a letter or a digit of any script. */
export function isLetterOrDigit(character: string): boolean {
    return LETTER_OR_DIGIT.test(character);
}

/** Whether `unit`, one code unit or none past a text's end, is one of `set`. */
export function among(set: string, unit: string | undefined): boolean {
    return unit !== undefined && set.includes(unit);
}

/**
 * Whether every character of `text` is one of `set`, which every one of an empty text is. Each set
 * here is ASCII, so a character beyond it is none of one.
 */
export function madeOf(set: string, text: string): boolean {
    for (const character of text) {
        if (!set.includes(character)) {
            return false;
        }
    }
    return true;
}

/** Whether a character of `text` is one of `set`. */
export function holdsAny(set: string, text: string): boolean {
    for (const character of text) {
        if (set.includes(character)) {
            return true;
        }
    }
    return false;
}

/**
 * The runs of `text` between Unicode's white space, as Rust's `split_whitespace` parts a text. It
 * is read a character at a time: a pattern would read a long run of white space again from each
 * of its characters.
 */
export function spaceParted(text: string): string[] {
    const words: string[] = [];
    let word = '';
    for (const character of `${text} `) {
        if (!isWhite(character)) {
            word += character;
        } else if (word !== '') {
            words.push(word);
            word = '';
        }
    }
    return words;
}

/** Whether `text` holds white space anywhere. No token but a list of class names holds any. */
export function spaced(text: string): boolean {
    return Array.from(text).some((character) => isWhite(character));
}

/** Whether `text` holds no letter and no digit: marks, punctuation, emoji. */
export function isSymbol(text: string): boolean {
    return !Array.from(text).some((character) => isLetterOrDigit(character));
}

/**
 * The bytes of a text read from the front, for the grammars that are ASCII: each is asked a code
 * unit at a time, and a unit of a character beyond ASCII matches nothing they ask for.
 */
export class Cursor {
    readonly #text: string;
    #at: number;

    /** `text` from its code unit `at` on. */
    constructor(text: string, at = 0) {
        this.#text = text;
        this.#at = at;
    }

    /** The code unit that is next, where one is left. */
    peek(): string | undefined {
        return this.#text[this.#at];
    }

    /** How many code units of the text are behind this place. */
    place(): number {
        return this.#at;
    }

    /** Whether nothing is left. */
    done(): boolean {
        return this.#at >= this.#text.length;
    }

    /** The code units that are left. */
    rest(): string {
        return this.#text.slice(this.#at);
    }

    /**
     * Passes over `count` code units. No reader loops on this step: each counts what it passes
     * over first, so a reader ends whatever this does.
     */
    pass(count: number): void {
        this.#at += count;
    }

    /** Passes over the next code unit where it is one of `set`, and says whether it was. */
    eat(set: string): boolean {
        const found = among(set, this.peek());
        if (found) {
            this.pass(1);
        }
        return found;
    }

    /** Passes over every code unit that is one of `set`, and says how many they were. */
    eatWhile(set: string): number {
        let passed = 0;
        for (const unit of this.rest()) {
            if (!set.includes(unit)) {
                break;
            }
            passed += 1;
        }
        this.pass(passed);
        return passed;
    }
}
