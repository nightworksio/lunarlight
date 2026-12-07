// The vectors of `vectors/backoff/`, each with the kind of case its first directory says it is,
// which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return vectorsOf('backoff').map((vector) => ({
        ...vector,
        input: { ...vector.input, kind: vector.path.split('/')[0] },
    }));
}
