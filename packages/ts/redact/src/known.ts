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

import { RuleError } from './error.ts';
import type { Known } from './rules.ts';

/** What a redactor's `known` may hold: a {@link Secret}, or its value and name written out. */
export type KnownValue = Secret | Known;

/** What a redactor's `handed` and `markerKey` may be: a {@link Secret}, or its value as a text. */
export type SecretValue = Secret | string;

const EXPECTED = 'a known value is a Secret or a { value, name? } whose value is a text';
const HANDED = 'a value handed is a Secret or a text';
const KEY = 'the key markers are drawn with is a Secret or a text';

/**
 * Each of `given` as its value and its name, in the order they were given. Nothing is nothing.
 *
 * A blank value is passed on as it is, to be left out by the rules as every language leaves it out:
 * a credential that was never set.
 *
 * @throws {@link RuleError} of kind `known` where `given` is no list, or one of it is neither a
 * {@link Secret} nor an object whose `value` is a text and whose `name` is a text or nothing. What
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
    const { value, name } = one as { readonly value?: unknown; readonly name?: unknown };
    return checked(value, name, place, 'an object');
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
