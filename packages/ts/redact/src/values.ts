// What tells a value from a place for one, a word about one, and an ordinary word.

import { lossy, lower } from '@nightworksio/lunarlight-shared';

import { type Like, anyOf, has, members, noneOf } from './bytes.ts';
import { type Entry, position } from './keys.ts';
import { Pattern } from './pattern.ts';
import { MOST_LOOK, type Range, back, run } from './scan.ts';
import { RANDOM } from './shape.ts';

/** A place for a value, and not one: `$TOKEN`, `{token}`, `<token>`, `***`. */
export const PLACE: string = String.raw`^(?:\$\{?[A-Z_][A-Z0-9_]*\}?|\{+[A-Za-z_. ]*\}*|<[A-Za-z_ -]+>|%s|\*+|[|>][+-]?)$`;

/** Words that say something about a value and are none, and the schemes that stand before one. */
export const ABOUT: readonly string[] = [
    'none',
    'null',
    'nil',
    'undefined',
    'true',
    'false',
    'missing',
    'required',
    'optional',
    'invalid',
    'expired',
    'empty',
    'unset',
    'string',
    'str',
    '&str',
    'bearer',
    'basic',
];

/**
 * The fewest characters of a password that is told by how it reads. Less is the `app1:app1` of a
 * container's user, and the `2nd` of a second pass.
 */
export const SHORTEST_PASSWORD = 8;

/** The longest key there is. What is before that belongs to something else. */
export const MOST_KEY_BYTES = 64;

/**
 * A value, which of the keys it is under, and where the quote is that its marker is written between,
 * where it is written between one.
 */
export interface Found {
    readonly key: number;
    readonly value: Range;
    /**
     * The quote that closes the key, with the backslashes that escape it, where the value after a
     * quoted key is a number, or a list or an object that its bracket closes.
     */
    readonly quote?: Range;
}

export const isSpace: Like = anyOf(' \t');
/** Whether a key may have the byte in it. */
export const isName: Like = members((byte) => /[A-Za-z0-9_.-]/.test(String.fromCodePoint(byte)));
/** Whether a word goes on at the byte. */
export const isWord: Like = noneOf(' \t"\'\\');

const isAfter = anyOf('),:;]');
const isSetValue = noneOf('= \t');
const place = new Pattern(PLACE);
const random = new Pattern(RANDOM);

/** Whether a value is there, and not a place for one, or a word about one, or nothing. */
export function isReal(line: Uint8Array, [start, end]: Range): boolean {
    if (end - start > MOST_LOOK) {
        return true;
    }
    // `password=None):` is a parameter that has no value by default.
    const about = word(line, [start, back(line, isAfter, end, start)]);
    return end > start && !ABOUT.includes(about) && !place.test(line.subarray(start, end));
}

/**
 * Whether what is there reads as a random value, of at least `shortest` bytes. What is longer than
 * any word is one.
 */
export function isRandom(line: Uint8Array, [start, end]: Range, shortest = 0): boolean {
    const length = end - start;
    return length > MOST_LOOK || (length >= shortest && random.test(line.subarray(start, end)));
}

/** The word that is there, in lower case. Nothing where it is longer than any word. */
export function word(line: Uint8Array, [start, end]: Range): string {
    return end - start > MOST_LOOK ? '' : lower(lossy(line.subarray(start, end)));
}

/** Which of `keys` the name is that is there, and the name. */
export function named(
    line: Uint8Array,
    [start, end]: Range,
    keys: readonly Entry[],
): readonly [key: number, name: string] | undefined {
    return lookup(lossy(line.subarray(Math.max(start, end - MOST_KEY_BYTES), end)), keys);
}

export function lookup(
    name: string,
    keys: readonly Entry[],
): readonly [key: number, name: string] | undefined {
    const key = position(keys, name);
    return key < 0 ? undefined : [key, name];
}

/** Whether a setting starts at `from`: a name, and an `=` with a value after it. */
export function startsSetting(line: Uint8Array, from: number): boolean {
    const name = run(line, isName, from);
    return name > from && has(line, '=', name) && isSetValue(line[name + 1]);
}
