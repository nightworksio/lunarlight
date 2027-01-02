// The functions for numbers: `:number`, `:integer`, `:offset` and `:percent`.
import { trimmedEnd } from '@nightworksio/lunarlight-shared';
import type { Tag } from '@nightworksio/lunarlight-locale';

import { Decimal, type Mode, type SignDisplay } from './decimal.ts';
import type { FunctionErrorKind } from './error.ts';
import { type Called, type Resolved, type Taken, textOf } from './function.ts';
import { numberText } from './localize.ts';
import { Plural, find } from './plural.ts';

/** How many digits after the decimal point are written when a message does not say, as in ICU and in JavaScript. */
const FRACTION = 3;

/** How many digits are written when a message asks for at least so many. */
const SIGNIFICANT = 21;

/** The increments there are, each of which is 1, 2, 5 or 25 with zeros. */
const INCREMENTS: ReadonlySet<string> = new Set([
    '1',
    '2',
    '5',
    '10',
    '20',
    '25',
    '50',
    '100',
    '200',
    '250',
    '500',
    '1000',
    '2000',
    '2500',
    '5000',
]);

/** The options a number is given to another function with, in the order of their bytes. */
const KNOWN: readonly string[] = [
    'maximumFractionDigits',
    'maximumSignificantDigits',
    'minimumFractionDigits',
    'minimumIntegerDigits',
    'minimumSignificantDigits',
    'roundingIncrement',
    'roundingMode',
    'roundingPriority',
    'select',
    'signDisplay',
    'trailingZeroDisplay',
    'useGrouping',
];

const MODES: ReadonlyMap<string, Mode> = new Map<string, Mode>([
    ['ceil', 'ceil'],
    ['floor', 'floor'],
    ['halfCeil', 'halfCeil'],
    ['halfFloor', 'halfFloor'],
    ['expand', 'expand'],
    ['trunc', 'trunc'],
    ['halfExpand', 'halfExpand'],
    ['halfTrunc', 'halfTrunc'],
    ['halfEven', 'halfEven'],
]);

const PRIORITIES: ReadonlyMap<string, boolean | undefined> = new Map([
    ['auto', undefined],
    ['morePrecision', true],
    ['lessPrecision', false],
]);

const STRIPS: ReadonlyMap<string, boolean> = new Map([
    ['auto', false],
    ['stripIfInteger', true],
]);

/** The rules a number chooses its plural category by, or none where it is chosen by itself alone. */
const SELECTS: ReadonlyMap<string, ((locale: Tag) => Plural) | undefined> = new Map([
    ['plural', (locale: Tag) => Plural.cardinal(locale)],
    ['ordinal', (locale: Tag) => Plural.ordinal(locale)],
    ['exact', undefined],
]);

const SIGNS: ReadonlyMap<string, SignDisplay> = new Map<string, SignDisplay>([
    ['auto', 'auto'],
    ['always', 'always'],
    ['exceptZero', 'exceptZero'],
    ['negative', 'negative'],
    ['never', 'never'],
]);

/**
 * The fewest digits before the first separator of groups each way of grouping asks for, beside
 * those of the locale: always is auto, as ICU4X has it for a number that is no amount of money,
 * and never asks for more than any number has.
 */
const GROUPINGS: ReadonlyMap<string, number> = new Map([
    ['auto', 1],
    ['always', 1],
    ['min2', 2],
    ['never', Infinity],
]);

/** The options a function is asked for with, and what is wrong with them. */
export class Asked {
    readonly options: Map<string, Taken> = new Map<string, Taken>();
    readonly errors: FunctionErrorKind[] = [];

    /**
     * An option, when `read` knows its value, in a list of one. Another value, and one that is no
     * text, is an error, and the option is as if it was not there.
     */
    take<T>(
        name: string,
        read: (value: string) => readonly [T] | undefined,
    ): readonly [T] | undefined {
        const option = this.options.get(name);
        if (option === undefined) {
            return undefined;
        }
        const value = textOf(option);
        const known = value === undefined ? undefined : read(value);
        if (known === undefined) {
            this.options.delete(name);
            this.errors.push('bad_option');
        }
        return known;
    }

    /** An option that is one of `known`, by its name. */
    pick<T>(name: string, known: ReadonlyMap<string, T>): readonly [T] | undefined {
        return this.take(name, (value) => (known.has(value) ? [known.get(value) as T] : undefined));
    }

    /** An option that is a small number of digits. */
    digits(name: string): number | undefined {
        return this.take(name, (value) => {
            const read = small(value);
            return read === undefined ? undefined : [read];
        })?.[0];
    }
}

/** A number as it is when no function says how. Nothing is chosen by it. */
export function plain(number: Decimal, locale: Tag): Resolved {
    const asked = new Asked();
    const written = number.copy();
    round(asked, written, FRACTION);
    return { value: number, text: write(asked, written, locale), direction: locale.direction() };
}

/** `:number`, `:integer`, `:offset` and `:percent`: what the number resolves to, or the kind of error. */
export function numeric(name: string, call: Called): Resolved | FunctionErrorKind {
    const operand = call.operand;
    if (operand === undefined || Array.isArray(operand.value)) {
        return 'bad_operand';
    }
    let number =
        typeof operand.value === 'string'
            ? Decimal.number(operand.value)
            : (operand.value as Decimal);
    if (number === undefined) {
        return 'bad_operand';
    }
    const [asked, hidden] = askedOf(name, operand, call);
    if (name === 'offset') {
        const moved = offset(number, call);
        if (typeof moved === 'string') {
            return moved;
        }
        number = moved;
    } else if (name === 'integer') {
        number = number.rounded();
    }
    const written = number.copy();
    if (name === 'percent') {
        written.multiplyPow10(2);
    }
    round(asked, written, name === 'integer' || name === 'percent' ? 0 : FRACTION);
    const chooses = keys(asked, written, call.locale);
    let text = write(asked, written, call.locale);
    if (name === 'percent') {
        text = (find('percent', call.locale) ?? '0%').split('0').join(text);
    }
    return {
        value: number,
        text,
        // In the order of their names, as they are taken from `KNOWN`.
        options: asked.options,
        chooses: hidden ? undefined : chooses,
        direction: call.locale.direction(),
        errors: asked.errors,
    };
}

/** Whether the function of numbers `name` knows `option`, one of `KNOWN`. */
function knows(name: string, option: string): boolean {
    switch (name) {
        case 'integer':
            return ![
                'maximumFractionDigits',
                'minimumFractionDigits',
                'minimumSignificantDigits',
            ].includes(option);
        case 'percent':
            return !['minimumIntegerDigits', 'roundingIncrement', 'select'].includes(option);
        default:
            return true;
    }
}

/**
 * The options a number is asked for with, its own before those of the function before it. And
 * whether nothing can be chosen by it.
 */
function askedOf(name: string, operand: Taken, call: Called): [Asked, boolean] {
    const asked = new Asked();
    // An option no function has is left out, or a long row of declarations would have ever more
    // of them.
    for (const option of KNOWN.filter((known) => knows(name, known))) {
        const value = call.options.get(option) ?? operand.options.get(option);
        if (value !== undefined) {
            asked.options.set(option, value);
        }
    }
    // How to choose is written where the variants are, or a translator could not know which keys
    // there can be.
    const elsewhere =
        (operand.options.has('select') || call.variable.includes('select')) &&
        knows(name, 'select');
    if (elsewhere) {
        asked.options.delete('select');
        asked.errors.push('bad_option');
    }
    return [asked, elsewhere];
}

/**
 * Of `one` and `other`, the one `pick` (`Math.min` or `Math.max`) chooses by their first, and where
 * those are the same, by their second.
 */
function chosen(
    pick: (...values: number[]) => number,
    one: readonly [number, number],
    other: readonly [number, number],
): [number, number] {
    const end = pick(one[0], other[0]);
    const zeros = [one, other].filter(([at]) => at === end).map(([, last]) => last);
    return [end, pick(...zeros)];
}

/**
 * Rounds a number to what is written of it, zeros included: with `fraction` digits after the
 * point, where nothing else is asked.
 */
function round(asked: Asked, number: Decimal, fraction: number): void {
    const fewest = asked.digits('minimumFractionDigits') ?? 0;
    const longest = Math.max(asked.digits('maximumFractionDigits') ?? fraction, fewest);
    const byFraction: [number, number] = [-longest, -fewest];
    const first = number.start() + 1;
    const leastSignificant = asked.digits('minimumSignificantDigits');
    const mostSignificant = asked.digits('maximumSignificantDigits');
    let bySignificant: [number, number] | undefined;
    if (leastSignificant !== undefined || mostSignificant !== undefined) {
        const fewestSignificant = leastSignificant ?? 1;
        bySignificant = [
            first - Math.max(mostSignificant ?? SIGNIFICANT, fewestSignificant),
            first - fewestSignificant,
        ];
    }
    const priority = asked.pick('roundingPriority', PRIORITIES)?.[0];
    let end: number;
    let zeros: number;
    if (bySignificant === undefined) {
        [end, zeros] = byFraction;
    } else if (priority === undefined) {
        [end, zeros] = bySignificant;
    } else {
        // More precision is the position further down, and less the one further up.
        [end, zeros] = chosen(priority ? Math.min : Math.max, byFraction, bySignificant);
    }
    const [increment, power] = asked.take('roundingIncrement', increments)?.[0] ?? [1, 0];
    const mode = asked.pick('roundingMode', MODES)?.[0] ?? 'halfExpand';
    number.round(end + power, mode, increment);
    number.trimEnd();
    number.padEnd(zeros);
    if (asked.pick('trailingZeroDisplay', STRIPS)?.[0] === true) {
        number.trimEndIfInteger();
    }
}

/** The keys a number chooses: itself, then its plural category. */
function keys(asked: Asked, number: Decimal, locale: Tag): string[] {
    const [rules] = asked.pick('select', SELECTS) ?? [(at: Tag) => Plural.cardinal(at)];
    const keys = [number.shortest()];
    if (rules !== undefined) {
        keys.push(rules(locale).category(number));
    }
    return keys;
}

/** A number as the locale writes it, with the digits, the sign and the groups asked for. */
function write(asked: Asked, number: Decimal, locale: Tag): string {
    number.padStart(asked.digits('minimumIntegerDigits') ?? 1);
    number.signDisplay(asked.pick('signDisplay', SIGNS)?.[0] ?? 'auto');
    const fewest = asked.pick('useGrouping', GROUPINGS)?.[0] ?? 1;
    return numberText(locale, number.toString(), fewest);
}

/** The number an `:offset` makes of `number`, or the kind of error. */
function offset(number: Decimal, call: Called): Decimal | FunctionErrorKind {
    const add = textOf(call.options.get('add'));
    const subtract = textOf(call.options.get('subtract'));
    let by: number | undefined;
    if (add !== undefined && subtract === undefined) {
        by = small(add);
    } else if (add === undefined && subtract !== undefined) {
        const read = small(subtract);
        by = read === undefined ? undefined : -read;
    }
    if (by === undefined) {
        return 'bad_option';
    }
    return number.plus(by) ?? 'unsupported_operation';
}

/** A number from 0 to 99, written without anything around it. */
function small(text: string): number | undefined {
    return /^(?:0|[1-9]\d?)$/.test(text) ? Number(text) : undefined;
}

/** An increment, and the zeros after it. */
function increments(text: string): readonly [readonly [number, number]] | undefined {
    if (!INCREMENTS.has(text)) {
        return undefined;
    }
    return [[Number(trimmedEnd(text, '0')), text.split('0').length - 1]];
}
