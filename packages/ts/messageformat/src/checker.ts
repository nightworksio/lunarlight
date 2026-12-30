// What is wrong with a message that can be read: as a message of its language, and as a
// translation. A finding is its kind, the name it is about and its place.
import { append, byBytes } from '@nightworksio/lunarlight-shared';
import type { Tag } from '@nightworksio/lunarlight-locale';
import { nearest } from '@nightworksio/lunarlight-named';

import { Decimal } from './decimal.ts';
import { marksOf, unpaired } from './marks.ts';
import { needs } from './needs.ts';
import { CATEGORIES, Plural, isCategory } from './plural.ts';
import type { Expression, Pattern, Select, Tree } from './tree.ts';

/** What someone should look at in a message. */
export type FindingKind =
    | 'missing_category'
    | 'unused_category'
    | 'bad_variant_key'
    | 'unpaired_markup'
    | 'missing_argument'
    | 'unknown_argument'
    | 'other_argument_kind'
    | 'missing_markup'
    | 'unknown_markup';

/**
 * Something someone should look at in a message: its kind, the name it is about, and its place,
 * and where the name is a slip of one there is, the one it most likely meant: for a key of a number
 * that is no category, the category nearest it, `one` for `onw`.
 */
export interface Finding {
    readonly kind: FindingKind;
    readonly name: string;
    readonly start: number;
    readonly end: number;
    readonly meant: string | undefined;
}

/** How a variant is chosen by a number: by these rules, or by nothing but numbers, and whether it is never a fraction. */
type Numbers = readonly [Plural | undefined, boolean];

/** What is wrong with the message in the language it is written in: its plural categories, and markup that is not paired. */
export function check(message: Tree, locale: Tag): Finding[] {
    const checker = new Checker(Plural.cardinal(locale), Plural.ordinal(locale));
    for (const declaration of message.declarations) {
        const numbers = checker.numbers(declaration.value);
        if (numbers !== undefined) {
            checker.declared.set(declaration.name, numbers);
        }
    }
    checker.pattern(message.pattern);
    return checker.findings;
}

/** What is wrong with `message` as a translation of `source`: its arguments, what it takes them for, and its markup. */
export function compare(message: Tree, source: Tree): Finding[] {
    const findings: Finding[] = [];
    const find = (kind: FindingKind, name: string, start: number, end: number): void => {
        findings.push({ kind, name, start, end, meant: undefined });
    };
    const needed = new Map(needs(message).map((argument) => [argument.name, argument]));
    const known = new Map(needs(source).map((argument) => [argument.name, argument]));
    for (const argument of known.values()) {
        if (!needed.has(argument.name)) {
            find('missing_argument', argument.name, argument.start, argument.end);
        }
    }
    for (const argument of needed.values()) {
        const there = known.get(argument.name);
        if (there === undefined) {
            find('unknown_argument', argument.name, argument.start, argument.end);
        } else if (argument.kinds.some((kind) => !there.kinds.includes(kind))) {
            find('other_argument_kind', argument.name, argument.start, argument.end);
        }
    }
    const [marked, theirs] = [allMarks(message), allMarks(source)];
    for (const [name, [start, end]] of theirs) {
        if (!marked.has(name)) {
            find('missing_markup', name, start, end);
        }
    }
    for (const [name, [start, end]] of marked) {
        if (!theirs.has(name)) {
            find('unknown_markup', name, start, end);
        }
    }
    return findings;
}

/** Every markup of a message by its name, and where it is first, in the order of their names. */
function allMarks(message: Tree): Map<string, readonly [number, number]> {
    const found = new Map<string, readonly [number, number]>();
    const patterns: Pattern[] = [message.pattern];
    for (let pattern = patterns.pop(); pattern !== undefined; pattern = patterns.pop()) {
        for (const [, name, start, end] of marksOf(pattern)) {
            const first = found.get(name);
            // Two marks of one name at the same place are in the same text.
            if (first === undefined || Math.min(start, first[0]) === start) {
                found.set(name, [start, end]);
            }
        }
        append(patterns, variants(pattern));
    }
    return new Map([...found].sort(([one], [other]) => byBytes(one, other)));
}

/** The patterns a pattern chooses between. */
function variants(pattern: Pattern): Pattern[] {
    return pattern.flatMap((part) =>
        part.type === 'select' ? part.variants.map((variant) => variant.pattern) : [],
    );
}

/** Whether there is a key for each whole number of a category. A category with a number in every hundred has one in the first two. */
function covers(rules: Plural, category: string, seen: ReadonlySet<string>): boolean {
    return Array.from({ length: 200 }, (_, number) => String(number)).every(
        (number) => rules.category(Decimal.integer(number)) !== category || seen.has(number),
    );
}

class Checker {
    readonly findings: Finding[] = [];
    /**
     * How a variant is chosen by each declared variable that is a number: by the rules, or by
     * nothing but numbers where there are none, and whether it is never a fraction.
     */
    readonly declared = new Map<string, Numbers>();
    readonly #cardinal: Plural;
    readonly #ordinal: Plural;

    constructor(cardinal: Plural, ordinal: Plural) {
        this.#cardinal = cardinal;
        this.#ordinal = ordinal;
    }

    /** How a variant is chosen by this, when it is a number. */
    numbers(expression: Expression): Numbers | undefined {
        const called = expression.function;
        if (called === undefined) {
            const operand = expression.operand;
            return operand?.variable === true ? this.declared.get(operand.value) : undefined;
        }
        let whole: boolean;
        if (called.name === 'integer') {
            whole = true;
        } else if (
            called.name === 'number' ||
            called.name === 'offset' ||
            called.name === 'percent'
        ) {
            whole = false;
        } else {
            return undefined;
        }
        const select = called.options.find((option) => option.name === 'select')?.value;
        const how = select !== undefined && !select.variable ? select.value : undefined;
        if (how === 'exact') {
            return [undefined, whole];
        }
        return [how === 'ordinal' ? this.#ordinal : this.#cardinal, whole];
    }

    pattern(pattern: Pattern): void {
        for (const [, name, start, end] of unpaired(marksOf(pattern))) {
            this.find('unpaired_markup', name, start, end);
        }
        for (const part of pattern) {
            if (part.type === 'select') {
                for (const [at, selector] of part.selectors.entries()) {
                    const numbers = this.numbers(selector);
                    if (numbers !== undefined) {
                        this.keys(part, at, numbers);
                    }
                }
            }
        }
        for (const variant of variants(pattern)) {
            this.pattern(variant);
        }
    }

    /** Checks the keys for the selector that is at `at`. */
    keys(select: Select, at: number, [rules, whole]: Numbers): void {
        const has = rules?.categories() ?? [];
        const seen = new Set<string>();
        for (const variant of select.variants) {
            const key = variant.keys[at];
            if (key === undefined || seen.has(key)) {
                continue;
            }
            seen.add(key);
            if (Decimal.isNumber(key)) {
                continue;
            }
            if (!isCategory(key)) {
                const meant = nearest(key, CATEGORIES);
                this.find('bad_variant_key', key, variant.start, variant.end, meant);
            } else if (!has.some(([category]) => category === key)) {
                this.find('unused_category', key, variant.start, variant.end);
            }
        }
        for (const [category, number] of has) {
            const fractions = whole && number.includes('.');
            const covered =
                seen.has(number) && rules !== undefined && covers(rules, category, seen);
            const there = category === 'other' || seen.has(category);
            if (!there && !covered && !fractions) {
                this.find('missing_category', category, select.start, select.end);
            }
        }
    }

    find(kind: FindingKind, name: string, start: number, end: number, meant?: string): void {
        this.findings.push({ kind, name, start, end, meant });
    }
}
