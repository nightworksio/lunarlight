// The vectors of `vectors/yaml/`, each with the kind of case its first directory says it is, which
// its answer reads as `kind`, and with each float it expects written as this runner writes the
// double it reads as, so that two spellings of one double are one answer.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

import { float } from './float.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return vectorsOf('yaml').map((vector) => ({
        ...vector,
        input: {
            ...vector.input,
            kind: vector.path.split('/')[0],
            ...(vector.path.startsWith('edit/') ? { how: vector.path.split('/')[1] } : {}),
        },
        expect: expected(vector.expect),
    }));
}

/** `expect` with each `{ "$float": text }` in it written as {@link float} writes its double. */
export function expected(expect: unknown): unknown {
    if (Array.isArray(expect)) {
        return expect.map(expected);
    }
    if (typeof expect !== 'object' || expect === null) {
        return expect;
    }
    const entries = Object.entries(expect as Record<string, unknown>);
    const [only] = entries;
    if (entries.length === 1 && only?.[0] === '$float') {
        const written = only[1];
        if (typeof written !== 'string') {
            throw new TypeError('a float is written as text');
        }
        const reads = { nan: Number.NaN, inf: Infinity, '-inf': -Infinity }[written];
        return float(reads ?? Number(written));
    }
    return Object.fromEntries(entries.map(([name, value]) => [name, expected(value)]));
}
