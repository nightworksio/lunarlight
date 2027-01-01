// The secrets a redactor is handed, read once into the texts it looks for: the known values, the
// values handed, and the key markers are drawn with.
//
// The Rust crate takes each of them as a `Secret`, and so do the Python and Go packages, so a
// `Secret` is what this package takes too, beside the plain form each has: a known value's value and
// name written out as `{ value, name }`, and a text for the others. What JavaScript hands over is
// not checked by a compiler, and a value of another shape read as one of these would be looked for
// as `undefined`, found between every two letters: one that is no text is refused here instead,
// before any rule is made of it.

import { Secret } from '@nightworksio/lunarlight-secret';

import { isBlank } from './bytes.ts';
import { RuleError } from './error.ts';
import type { Known } from './rules.ts';

/**
 * A known value written out: its value, as a text or a {@link Secret}, its name, which is the secret's
 * where none is given, and the text it is replaced by where the marker is not to be.
 */
export interface KnownAs {
    readonly value: string | Secret;
    /** What a report calls it. */
    readonly name?: string | undefined;
    /**
     * What is written in place of it, and not the marker: one fixed text for some values, in the same
     * redactor.
     *
     * It is a marker as `marker` is: one already in a text is left as it is, and no rule reads into it
     * or across it, so redacting twice is redacting once. It is written so whatever `namedKnown` and
     * `markerKey` say, and a report counts the value by its name.
     *
     * Where a marker stands for several matches, it is written where every known value among them has
     * it, also with what a key or a shape took beside them. Where known values of two replacements, or
     * of one and none, overlap, the marker is written. A value that is known with one and without one
     * has it. Under a key in a document, the value is written as the marker, as the whole of it goes.
     *
     * It is refused, as `replacement`, where a marker would be refused, where it and another marker the
     * redactor writes begin or end as the other does, or where it holds a known value, escaped or not,
     * which it would show wherever it is written.
     */
    readonly replacement?: string | undefined;
}

/** What a redactor's `known` may hold: a {@link Secret}, or its value and name written out. */
export type KnownValue = Secret | KnownAs;

/** What a redactor's `handed` and `markerKey` may be: a {@link Secret}, or its value as a text. */
export type SecretValue = Secret | string;

const EXPECTED =
    'a known value is a Secret or a { value, name?, replacement? } whose value is a text or a Secret';
const HANDED = 'a value handed is a Secret or a text';
const KEY = 'the key markers are drawn with is a Secret or a text';

/**
 * Each of `given` as its value and its name, in the order they were given. Nothing is nothing.
 *
 * A blank value is passed on as it is, to be left out by the rules as every language leaves it out:
 * a credential that was never set.
 *
 * @throws {@link RuleError} of kind `known` where `given` is no list, or one of it is neither a
 * {@link Secret} nor an object whose `value` is a text or a {@link Secret} and whose `name` and
 * `replacement` are each a text or nothing. What
 * it says is where the value stands and what it is, never the value.
 */
export function knownValues(given: unknown): Known[] {
    if (given === undefined || given === null) {
        return [];
    }
    if (!Array.isArray(given)) {
        throw new RuleError(
            'known',
            `the known values are a list, and this is ${kind(given)}; ${EXPECTED}`,
        );
    }
    return given.map((one: unknown, place) => read(one, place));
}

/**
 * Each of `given`, the values handed, as a text, in the order they were given. Nothing is nothing.
 * A blank one is passed on, to be left out by the rules.
 *
 * @throws {@link RuleError} of kind `known`, as the Rust crate refuses values handed, where `given`
 * is no list, or one of it is neither a text nor a {@link Secret} whose value is one. What it says
 * is where the value stands and what it is, never the value.
 */
export function handedValues(given: unknown): string[] {
    if (given === undefined || given === null) {
        return [];
    }
    if (!Array.isArray(given)) {
        throw new RuleError(
            'known',
            `the values handed are a list, and this is ${kind(given)}; ${HANDED}`,
        );
    }
    return given.map((one: unknown, place) => text(one, `value handed ${place}`, 'known', HANDED));
}

/**
 * The key markers are drawn with, as a text, where one is given.
 *
 * @throws {@link RuleError} of kind `marker_key` where it is neither a text nor a {@link Secret}
 * whose value is one, saying what it is and never what it holds.
 */
export function markerKeyOf(given: unknown): string | undefined {
    return given === undefined || given === null
        ? undefined
        : text(given, 'the key markers are drawn with', 'marker_key', KEY);
}

function text(
    one: unknown,
    said: string,
    refused: 'known' | 'marker_key',
    expected: string,
): string {
    const value = one instanceof Secret ? one.expose() : one;
    if (typeof value !== 'string') {
        const what = one instanceof Secret ? `a Secret whose value is ${kind(value)}` : kind(one);
        throw new RuleError(refused, `${said} is ${what}; ${expected}`);
    }
    return value;
}

function read(one: unknown, place: number): Known {
    if (one instanceof Secret) {
        return checked(one.expose(), one.name, place, 'a Secret');
    }
    if (typeof one !== 'object' || one === null || Array.isArray(one)) {
        throw new RuleError('known', `known value ${place} is ${kind(one)}; ${EXPECTED}`);
    }
    const { value, name, replacement } = one as Record<string, unknown>;
    const known =
        value instanceof Secret
            ? checked(value.expose(), name ?? value.name, place, 'an object')
            : checked(value, name, place, 'an object');
    if (replacement === undefined) {
        return known;
    }
    if (typeof replacement !== 'string') {
        throw new RuleError(
            'known',
            `known value ${place} is an object whose replacement is ${kind(replacement)}; a replacement is a text, or nothing`,
        );
    }
    return { ...known, replacement };
}

/**
 * The values of `known` that are looked for, and the name of each that is not, as it is shorter than
 * `shortest` characters, where it has one. A blank one was never set, and is none to tell of. One that
 * is known with a replacement and without one is known with it.
 *
 * @throws RangeError where `shortest` is not a whole number above 0.
 */
export function longEnough(
    known: readonly Known[],
    shortest = 1,
): { readonly long: readonly Known[]; readonly leftOut: readonly (string | undefined)[] } {
    if (!Number.isInteger(shortest) || shortest < 1) {
        throw new RangeError(
            `the shortest known value is a whole number of characters above 0, and not ${String(shortest)}`,
        );
    }
    const replaced = known.filter(({ replacement }) => replacement !== undefined);
    const own = new Set(replaced.map(({ value }) => value));
    const plain = known.filter((one) => one.replacement === undefined && !own.has(one.value));
    const [long, leftOut]: [Known[], (string | undefined)[]] = [[], []];
    for (const one of [...plain, ...replaced]) {
        // A character is a code point, as the Rust crate counts one.
        if (Array.from(one.value).length >= shortest) {
            long.push(one);
        } else if (!isBlank(one.value)) {
            leftOut.push(one.name);
        }
    }
    return { long, leftOut };
}

function checked(value: unknown, name: unknown, place: number, what: string): Known {
    if (typeof value !== 'string') {
        throw new RuleError(
            'known',
            `known value ${place} is ${what} whose value is ${kind(value)}; ${EXPECTED}`,
        );
    }
    if (name !== undefined && typeof name !== 'string') {
        throw new RuleError(
            'known',
            `known value ${place} is ${what} whose name is ${kind(name)}; a name is a text, or nothing`,
        );
    }
    return name === undefined ? { value } : { value, name };
}

/** What a value is, said without anything of it. */
function kind(value: unknown): string {
    if (value === null) {
        return 'null';
    }
    if (Array.isArray(value)) {
        return 'a list';
    }
    if (value === undefined) {
        return 'missing';
    }
    const type = typeof value;
    return type === 'object' ? 'an object' : `a ${type}`;
}
