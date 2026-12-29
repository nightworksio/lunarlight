// What this package answers for a vector of `vectors/merge/`, whose shapes are written at the head
// of `crates/lunarlight-merge/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import {
    type Fields,
    type Places,
    fields,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    EQUAL,
    type Hunk,
    type Judge,
    Limits,
    type Markers,
    type Merged,
    merge,
    mergeText,
} from '../src/index.ts';

/**
 * The name of the digest the vectors of `keyed/digest/` are judged by, as the crate's `tables.json`
 * names it: a text's digest is the text up to its first {@link DIGEST_CUT}, or all of it where it
 * has none. It stands for a digest somebody keeps.
 */
export const DIGEST = 'first-word';

/** Where the digest of a text ends, as the crate's `tables.json` says. */
export const DIGEST_CUT = ' ';

/** The digest of `value`. */
function digest(value: string): string {
    const cut = value.indexOf(DIGEST_CUT);
    return cut === -1 ? value : value.slice(0, cut);
}

/**
 * The judge of a base that holds the digest of each value as it was: a side changed a key where its
 * value's digest is not the base's, and two values are the same where their digests are.
 */
const DIGESTED: Judge<string, string> = {
    changed: (_key, base, side) => base !== (side === undefined ? undefined : digest(side)),
    same: (a, b) => digest(a) === digest(b),
};

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'keyed':
            return keyed(fields(rest, ['base', 'ours', 'theirs', 'judge']));
        case 'text':
            return merged(fields(rest, ['base', 'ours', 'theirs', 'limits', 'markers']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/** What a refusal names beside its kind: the text it is about. */
export const places: Places = placesNamed('version');

/** The map `object` writes, each value as `read` reads it. */
function map<V>(object: unknown, read: (value: unknown) => V): Map<string, V> {
    return new Map(Object.entries(fields(object)).map(([key, value]) => [key, read(value)]));
}

/** The vector's maps merged, as its judge tells a change. */
function keyed(input: Fields): unknown {
    const judge = optional(input['judge']) ?? 'equal';
    const of = <V>(name: string, read: (value: unknown) => V): Map<string, V> =>
        map(input[name], read);
    if (judge === 'equal') {
        const whole = (value: unknown): unknown => value;
        return settled(merge(of('base', whole), of('ours', whole), of('theirs', whole), EQUAL));
    }
    if (judge === 'digest') {
        return settled(merge(of('base', text), of('ours', text), of('theirs', text), DIGESTED));
    }
    throw new TypeError(`no judge ${judge}`);
}

/** A merge of maps, as a vector writes it. */
function settled(merged: Merged<unknown, unknown>): unknown {
    return {
        merged: Object.fromEntries(merged.merged),
        conflicts: merged.conflicts.map((conflict) => ({ ...conflict })),
    };
}

/** The vector's texts merged, and written with its markers. */
function merged(input: Fields): unknown {
    const woven = mergeText(text(input['base']), text(input['ours']), text(input['theirs']), {
        limits: limits(fields(input['limits'] ?? {}, ['lines', 'edits'])),
    });
    if ((woven.text() !== undefined) !== woven.clean) {
        throw new TypeError('a merge is a text where it is clean, and only there');
    }
    return {
        clean: woven.clean,
        hunks: woven.hunks().map(hunk),
        written: woven.written(markers(input['markers'])),
    };
}

/** A part of a merged text, as a vector writes it. */
function hunk(part: Hunk): unknown {
    return part.kind === 'clean'
        ? { clean: part.text }
        : { base: part.base, ours: part.ours, theirs: part.theirs };
}

/** The labels a vector writes its markers with, `ours` and `theirs` where it names none. */
function markers(given: unknown): Markers {
    if (given === undefined) {
        return { ours: 'ours', theirs: 'theirs' };
    }
    const { ours, theirs, base } = fields(given, ['ours', 'theirs', 'base']);
    const labels = { ours: text(ours), theirs: text(theirs) };
    return base === undefined ? labels : { ...labels, base: text(base) };
}

/** The limits a vector sets, each its default where it sets none. */
function limits(set: Fields): Limits {
    const number = (name: string): number | undefined => {
        const value = set[name];
        if (value !== undefined && typeof value !== 'number') {
            throw new TypeError(`${JSON.stringify(value)} is no number`);
        }
        return value;
    };
    const defaults = new Limits();
    const [lines, edits] = [number('lines'), number('edits')];
    return new Limits(lines ?? defaults.mostLines(), edits ?? defaults.mostEdits());
}

/** What `JSON.parse` hands a reviver beside a value: the text a primitive was written as. */
type Reviver = (key: string, value: unknown, context: { readonly source: string }) => unknown;

/**
 * Every number in `json` that not every language reads as written, which the corpus keeps out of a
 * case of the `equal` judge, whose numbers are compared as written: a float, which `JSON.parse`
 * reads as the integer it equals where it is one (`1.0`), and an integer past 2^53 − 1 in size,
 * which it reads as a neighbour. The crate's runner refuses the same.
 */
export function unalike(json: string): string[] {
    const found: string[] = [];
    const reviver: Reviver = (_key, value, context) => {
        if (
            typeof value === 'number' &&
            !(Number.isSafeInteger(value) && /^-?\d+$/u.test(context.source))
        ) {
            found.push(context.source);
        }
        return value;
    };
    JSON.parse(json, reviver as (key: string, value: unknown) => unknown);
    return found;
}
