// What this package answers for a vector of `vectors/glob/`, whose shapes are written at the head
// of `crates/lunarlight-glob/tests/vectors.rs`. The kind of a case is its first directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, text } from '../../tools/vectors.ts';
import {
    type Accepts,
    type Captures,
    Glob,
    Limits,
    MOST_BYTES,
    MOST_PRODUCT,
    MOST_SLOT,
    Options,
    keptBelow,
    staysBelow,
} from '../src/index.ts';

/** The fields that say how a glob is read. */
const READ = [
    'glob',
    'deep',
    'confined',
    'classes',
    'questions',
    'escapes',
    'segments',
    'strict',
    'slots',
    'most_bytes',
    'most_slot',
    'most_product',
];

/** The path a glob writes back from what it, or the glob `from`, took of the vector's path. */
function fill(input: Fields): string | null {
    const read = glob(input);
    const from =
        input['from'] === undefined ? read : Glob.with(text(input['from']), options(input));
    const captures = from.captures(text(input['path']));
    if (captures === undefined) {
        return null;
    }
    const values = Object.fromEntries(
        Object.entries(fields(input['values'] ?? {})).map(([name, value]) => [name, text(value)]),
    );
    const written = read.fill(captures, values);
    // What is written is a path the glob matches.
    if (!read.matches(written)) {
        throw new Error(`${written} is written and not matched`);
    }
    return written;
}

/** `value` as a yes or a no, `otherwise` where it was left out. */
function flag(value: unknown, otherwise: boolean): boolean {
    if (value === undefined) {
        return otherwise;
    }
    if (typeof value !== 'boolean') {
        throw new TypeError(`${JSON.stringify(value)} is no yes or no`);
    }
    return value;
}

/** `value` as a count, `otherwise` where it was left out. */
function count(value: unknown, otherwise: number): number {
    return value === undefined ? otherwise : number(value);
}

/** The options a vector reads its globs with. */
function options(input: Fields): Options {
    return new Options()
        .deep(flag(input['deep'], true))
        .confined(flag(input['confined'], false))
        .classes(flag(input['classes'], false))
        .questions(flag(input['questions'], true))
        .escapes(flag(input['escapes'], false))
        .segments(flag(input['segments'], true))
        .strict(flag(input['strict'], false))
        .slots(flag(input['slots'], false))
        .limits(
            new Limits()
                .bytes(count(input['most_bytes'], MOST_BYTES))
                .product(count(input['most_product'], MOST_PRODUCT))
                .slot(count(input['most_slot'], MOST_SLOT)),
        );
}

/** The glob a vector names, read as it says. */
function glob(input: Fields): Glob {
    return Glob.with(text(input['glob']), options(input));
}

/** Whether `held` is among the texts `texts` names, or `texts` was left out. */
function among(texts: unknown, held: string): boolean {
    return texts === undefined || list(texts).map(text).includes(held);
}

/**
 * What a slot may take, as a vector's `accepts` names it: for a slot's name, `{ texts, after }`,
 * the texts it may take and what may follow it, each any where it is left out. A slot whose name
 * it leaves out takes any text a `*` would.
 */
function accepting(value: unknown): Accepts {
    const named = new Map(
        Object.entries(fields(value ?? {})).map(([name, held]) => [
            name,
            fields(held, ['texts', 'after']),
        ]),
    );
    return ({ name, text: taken, after }) => {
        const accepted = named.get(name);
        return (
            accepted === undefined ||
            (among(accepted['texts'], taken) && among(accepted['after'], after))
        );
    };
}

/** What each wildcard took, as a vector writes it. */
function taken(captures: Captures): unknown[] {
    return Array.from(captures, ({ wildcard, name, text }) =>
        name === undefined ? { wildcard, text } : { wildcard, name, text },
    );
}

/** What each wildcard of a glob took of each path, under the path. */
function captures(input: Fields): Record<string, unknown> {
    const read = glob(input);
    const accepts = accepting(input['accepts']);
    return Object.fromEntries(
        list(input['paths']).map((path): [string, unknown] => {
            const found = read.capturesWith(text(path), accepts);
            // A path the predicate lets match is one the glob matches, and without a predicate the
            // two are the same paths.
            const matched = read.matches(text(path));
            if (
                (found !== undefined && !matched) ||
                (input['accepts'] === undefined && (found !== undefined) !== matched)
            ) {
                throw new Error(`${text(path)} is captured and matched apart`);
            }
            return [text(path), found === undefined ? null : taken(found)];
        }),
    );
}

/** Whether the two globs of an `overlap/` vector overlap, the same either way round. */
function overlap(input: Fields): boolean {
    const globs = list(input['globs']).map(text);
    if (globs.length !== 2) {
        throw new TypeError('an overlap is of two globs');
    }
    const [one, other] = globs.map((each) => Glob.with(each, options(input))) as [Glob, Glob];
    if (one.overlaps(other) !== other.overlaps(one)) {
        throw new Error(`${one.toString()} and ${other.toString()} overlap one way round alone`);
    }
    return one.overlaps(other);
}

/** The segments `path` keeps, which joined are kept as themselves. */
function kept(path: string): string[] {
    const segments = keptBelow(path);
    const again = keptBelow(segments.join('/'));
    if (again.length !== segments.length || again.some((each, at) => each !== segments[at])) {
        throw new Error(`${path} is kept as another path when it is read again`);
    }
    return segments;
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'match': {
            const read = glob(fields(rest, [...READ, 'paths']));
            return {
                base: read.base(),
                depth: read.depth() ?? null,
                literal: read.isLiteral(),
                matched: list(rest['paths']).filter((path) => read.matches(text(path))),
            };
        }
        case 'begins': {
            const read = glob(fields(rest, [...READ, 'texts']));
            return list(rest['texts']).filter((beginning) => read.couldMatch(text(beginning)));
        }
        case 'characters':
            return glob(fields(rest, READ)).literalCharacters();
        case 'overlap':
            return overlap(fields(rest, [...READ.slice(1), 'globs']));
        case 'below':
            staysBelow(text(fields(rest, ['path'])['path']));
            return null;
        case 'kept':
            return kept(text(fields(rest, ['path'])['path']));
        case 'captures':
        case 'word':
            return captures(fields(rest, [...READ, 'paths', 'accepts']));
        case 'fill':
            return fill(fields(rest, [...READ, 'path', 'from', 'values']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
