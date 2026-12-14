// A set of characters a pattern matches one of, and the places between characters it asks about.

/**
 * A place between two characters that a pattern asks about: the start of the text, its end, a word
 * boundary (between a word character and one that is not, or the start or the end of the text and
 * a word character), or anywhere a word boundary is not.
 */
export type Assertion = 'start' | 'end' | 'word' | 'not_word';

/** The last code point. */
const LAST = 0x10_ff_ff;

/** A range of code points, from the first to the last. */
export type Range = readonly [number, number];

/** ECMA-262's white space and line terminators, which `\s` names. */
const SPACES: readonly Range[] = [
    [0x09, 0x0d],
    [0x20, 0x20],
    [0xa0, 0xa0],
    [0x1680, 0x1680],
    [0x2000, 0x200a],
    [0x2028, 0x2029],
    [0x202f, 0x202f],
    [0x205f, 0x205f],
    [0x3000, 0x3000],
    [0xfeff, 0xfeff],
];

/** The line terminators, which `.` does not match. */
const LINE_ENDS: readonly Range[] = [
    [0x0a, 0x0a],
    [0x0d, 0x0d],
    [0x2028, 0x2029],
];

/** ASCII's word characters, which `\w` and `\b` name. */
const WORD: readonly Range[] = [
    [0x30, 0x39],
    [0x41, 0x5a],
    [0x5f, 0x5f],
    [0x61, 0x7a],
];

/** The digits, which `\d` names. */
const DIGITS: readonly Range[] = [[0x30, 0x39]];

/**
 * The sets an escape names, by the letter after the backslash, and whether it names their
 * complement.
 */
const ESCAPED: ReadonlyMap<string, readonly [readonly Range[], boolean]> = new Map<
    string,
    readonly [readonly Range[], boolean]
>([
    ['d', [DIGITS, false]],
    ['D', [DIGITS, true]],
    ['w', [WORD, false]],
    ['W', [WORD, true]],
    ['s', [SPACES, false]],
    ['S', [SPACES, true]],
]);

/** A set of characters, as ranges in order that neither overlap nor touch. */
export class Class {
    readonly ranges: readonly Range[];

    private constructor(ranges: readonly Range[]) {
        this.ranges = ranges;
    }

    /** The ranges, in order, merged where they overlap or touch. */
    static of(ranges: readonly Range[]): Class {
        // Of two ranges from one character, the merge keeps the higher end whichever is first.
        const sorted = [...ranges].sort(([low], [other]) => low - other);
        const merged: [number, number][] = [];
        for (const [low, high] of sorted) {
            const last = merged.at(-1);
            if (last !== undefined && low <= last[1] + 1) {
                last[1] = Math.max(last[1], high);
            } else {
                merged.push([low, high]);
            }
        }
        return new Class(merged);
    }

    /** The one character `one`. */
    static one(one: number): Class {
        return new Class([[one, one]]);
    }

    /** Every character but a line end, which `.` matches. */
    static dot(): Class {
        return Class.of(LINE_ENDS).complement();
    }

    /** The set `\d`, `\D`, `\w`, `\W`, `\s` or `\S` names, by the letter after the backslash. */
    static escaped(letter: string): Class | undefined {
        const named = ESCAPED.get(letter);
        if (named === undefined) {
            return undefined;
        }
        const [ranges, negated] = named;
        const set = Class.of(ranges);
        return negated ? set.complement() : set;
    }

    /** Every character it does not hold. */
    complement(): Class {
        const ranges: Range[] = [];
        let next = 0;
        for (const [low, high] of this.ranges) {
            if (low > next) {
                ranges.push([next, low - 1]);
            }
            if (high >= LAST) {
                return new Class(ranges);
            }
            next = high + 1;
        }
        ranges.push([next, LAST]);
        return new Class(ranges);
    }

    /** Whether it holds `one`. */
    holds(one: number): boolean {
        return this.ranges.some(([low, high]) => low <= one && one <= high);
    }
}
