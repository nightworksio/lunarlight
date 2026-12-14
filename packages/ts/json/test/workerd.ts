// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/json/parse/`, `edit/`,
// `session/`, `quoted/`, `pointer/`, `compact/`, `indented/`, `where/` and `duration/`. A
// document's canonical form is the Rust crate's alone.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** The kinds of case this package answers, each by the directory it is in. */
const ANSWERED = [
    'parse/',
    'edit/',
    'session/',
    'quoted/',
    'pointer/',
    'compact/',
    'indented/',
    'where/',
    'duration/',
];

/**
 * Each vector this package answers. A `where/` case holds what a `parse/` one does, so it is handed
 * over with its kind.
 */
export function cases(): Vector[] {
    return vectorsOf('json')
        .filter(({ path }) => ANSWERED.some((part) => path.startsWith(part)))
        .map((vector) =>
            vector.path.startsWith('where/')
                ? { ...vector, input: { ...vector.input, kind: 'where' } }
                : vector,
        );
}
