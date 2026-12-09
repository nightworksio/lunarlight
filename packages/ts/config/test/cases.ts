// The vectors of `vectors/config/`, each with the kind of case its first two directories say it
// is, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return vectorsOf('config').map((vector) => ({
        ...vector,
        input: { ...vector.input, kind: vector.path.split('/').slice(0, 2).join('/') },
    }));
}
