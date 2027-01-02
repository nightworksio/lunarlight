// The rules of a language for which form of a word goes with a number, CLDR's for every language
// that has any, and what else CLDR says of each locale, from `data.ts`, which is the crate's
// `data/locales.txt`, whose README says what its lines hold.
import type { Tag } from '@nightworksio/lunarlight-locale';
import { lower, trimmedEnd } from '@nightworksio/lunarlight-shared';

import { LOCALES } from './data.ts';
import type { Decimal } from './decimal.ts';

/** A plural category of CLDR. */
export type Category = 'zero' | 'one' | 'two' | 'few' | 'many' | 'other';

/** Every category there is, in its order. */
export const CATEGORIES: readonly Category[] = ['zero', 'one', 'two', 'few', 'many', 'other'];

/** Whether `name` is a category. */
export function isCategory(name: string): name is Category {
    return (CATEGORIES as readonly string[]).includes(name);
}

/** Every line, by its kind: the first field after the kind, and the rest of the line. */
const LINES = new Map<string, [string, string][]>();
for (const [line] of LOCALES.matchAll(/[^\n]+/g)) {
    // Every line has a kind and a field after it.
    const [kind, first, ...rest] = line.split(';') as [string, string, ...string[]];
    const lines = LINES.get(kind) ?? [];
    lines.push([first, rest.join(';')]);
    LINES.set(kind, lines);
}

/** Every line of this `kind`: the first field after the kind, and the rest of the line. */
export function lines(kind: string): readonly [string, string][] {
    return LINES.get(kind) ?? [];
}

function has(words: string, word: string): boolean {
    return words.split(' ').includes(word);
}

/**
 * What to look for a locale as: with its region, and without. A part the tag does not have is
 * written `undefined`, which is no language and no region.
 */
function candidates(locale: Tag): [string, string] {
    const language = String(locale.language);
    return [lower(`${language}-${String(locale.region)}`), language];
}

/** What the first line of this `kind` that is about the locale says of it. One about its region goes before one about its language. */
export function find(kind: string, locale: Tag): string | undefined {
    for (const tag of candidates(locale.canonical())) {
        for (const [tags, rest] of lines(kind)) {
            if (has(tags, tag)) {
                return rest;
            }
        }
    }
    return undefined;
}

/**
 * What the line of this `kind` about `und` says: what a locale on no line of it has. CLDR writes
 * one of every kind.
 */
export function undetermined(kind: string): string {
    const [[, rules]] = lines(kind).filter(([tags]) => has(tags, 'und')) as [[string, string]];
    return rules;
}

/** The operands of CLDR a number is asked by, each whole however long the number is. */
interface Operands {
    readonly i: bigint;
    readonly v: bigint;
    readonly f: bigint;
    readonly t: bigint;
}

/** A category, CLDR's samples of it, and its condition, which `other` has none of. */
type Rule = readonly [Category, string, string?];

export class Plural {
    readonly #rules: readonly Rule[];

    private constructor(rules: string) {
        this.#rules = rules
            .split(';')
            .map((rule) => rule.split(' ') as [Category, string, string?]);
    }

    /** The rules for how many there are: 1 file, 2 files. */
    static cardinal(locale: Tag): Plural {
        return Plural.of('cardinal', locale);
    }

    /** The rules for which one it is: the 1st, the 2nd. */
    static ordinal(locale: Tag): Plural {
        return Plural.of('ordinal', locale);
    }

    /** The rules of `locale`, or of `und`, which a language CLDR has no rules for has: `other` alone. */
    private static of(kind: string, locale: Tag): Plural {
        return new Plural(find(kind, locale) ?? undetermined(kind));
    }

    /** The form that goes with `number`. How it is written matters: some languages have another one for 1.0 than for 1. */
    category(number: Decimal): Category {
        const written = number.toString().slice(number.sign.length);
        const [whole, fraction = ''] = written.split('.') as [string, string?];
        const operands = {
            i: BigInt(whole),
            v: BigInt(fraction.length),
            f: BigInt(fraction),
            t: BigInt(trimmedEnd(fraction, '0')),
        };
        // The last rule, `other`, has no condition, and so one rule fits every number.
        const [[category]] = this.#rules.filter(
            ([, , condition]) => condition === undefined || fits(operands, condition),
        ) as [Rule, ...Rule[]];
        return category;
    }

    /**
     * The forms the language has, each with the first number it is for. One that is for fractions
     * alone has a fraction there.
     */
    categories(): [Category, string][] {
        return this.#rules.map(([category, samples]) => {
            const [integers, decimals] = samples.split('/') as [string, string];
            const first = integers === '' ? decimals : integers;
            return [category, String(first.split(/[,~\u2026]/)[0])];
        });
    }

    /**
     * The forms the language has, each with CLDR's samples of the numbers it is for: whole
     * numbers and numbers with a fraction, and whether CLDR's list of each goes on.
     */
    samples(): [Category, Samples][] {
        return this.#rules.map(([category, field]) => {
            // CLDR writes whole numbers, a `/`, and numbers with a fraction.
            const [integers, decimals] = field.split('/') as [string, string];
            const [whole, moreIntegers] = listed(integers);
            const [fractions, moreDecimals] = listed(decimals);
            return [category, { integers: whole, moreIntegers, decimals: fractions, moreDecimals }];
        });
    }
}

/** CLDR's samples of the numbers a plural category is for. */
export interface Samples {
    /** Whole numbers, at most 8. */
    readonly integers: readonly Sample[];
    /** Whether CLDR has more whole numbers than these. */
    readonly moreIntegers: boolean;
    /**
     * Numbers with a fraction, at most 8. A category that is for whole numbers alone has none,
     * and every ordinal one is.
     */
    readonly decimals: readonly Sample[];
    /** Whether CLDR has more numbers with a fraction than these. */
    readonly moreDecimals: boolean;
}

/**
 * A number, or a range of them, as CLDR writes a sample: `2~4` is 2, 3 and 4, and `0.0~1.5`
 * every number with one digit after the point between.
 */
export interface Sample {
    /** The first number, as CLDR writes it: `1.0` is not `1`. */
    readonly first: string;
    /** The last number, which is the first for a sample that is no range. */
    readonly last: string;
}

/** The samples a field writes, with commas between them, and whether `…` after them says that CLDR's list goes on. */
function listed(field: string): [Sample[], boolean] {
    const more = field.endsWith('\u2026');
    const entries = more ? field.slice(0, -1) : field;
    const samples = entries
        .split(',')
        .filter((entry) => entry !== '')
        .map((entry) => {
            const [first = entry, last = first] = entry.split('~');
            return { first, last };
        });
    return [samples, more];
}

/**
 * Whether the number fits a condition: one of the alternatives between `|`, of which all that is
 * between `&` must be so.
 */
function fits(operands: Operands, condition: string): boolean {
    return condition.split('|').some((all) => all.split('&').every((one) => holds(operands, one)));
}

/** Whether a comparison such as `n%10=2..4,9` is so. */
function holds(operands: Operands, comparison: string): boolean {
    const equals = comparison.indexOf('=');
    const left = comparison.slice(0, equals);
    const right = comparison.slice(equals + 1);
    const differs = left.endsWith('!');
    const [operand, modulus] = trimmedEnd(left, '!').split('%') as [string, string?];
    let value = 0n;
    if (operand === 'n' || operand === 'i') {
        value = operands.i;
    } else if (operand === 'v' || operand === 'f' || operand === 't') {
        value = operands[operand];
    }
    // Any other is how many zeros a short form such as "2M" leaves out: none.
    if (modulus !== undefined) {
        value %= BigInt(modulus);
    }
    const among = right.split(',').some((range) => {
        const [first, last = first] = range.split('..') as [string, string?];
        return BigInt(first) <= value && value <= BigInt(last);
    });
    // A fraction is none of the whole numbers.
    const whole = operand !== 'n' || operands.t === 0n;
    return (among && whole) !== differs;
}
