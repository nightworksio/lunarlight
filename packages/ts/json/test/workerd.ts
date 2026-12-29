// The cases `tools/workerd.ts` runs inside workerd: every vector of `vectors/json/`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** The kinds a case holding a text alone is handed over with, by the directory it is in. */
const KINDS: readonly (readonly [string, string])[] = [
    ['where/', 'where'],
    ['canonical/', 'canonical'],
    ['rpc/requests/', 'requests'],
    ['rpc/answers/', 'answers'],
];

/**
 * Each vector this package answers. A `where/` and a `canonical/` case hold what a `parse/` one
 * does, and an `rpc/requests/` or `rpc/answers/` case a text alone, so each is handed over with its
 * kind.
 */
export function cases(): Vector[] {
    return vectorsOf('json').map((vector) => {
        const kind = KINDS.find(([part]) => vector.path.startsWith(part))?.[1];
        return kind === undefined ? vector : { ...vector, input: { ...vector.input, kind } };
    });
}
