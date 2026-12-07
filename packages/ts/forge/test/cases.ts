// The vectors of `vectors/forge/`, each with what it does, which its first directory names and its
// answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Every vector, its input holding what it does. */
export function cases(): Vector[] {
    return vectorsOf('forge').map((vector) => ({
        ...vector,
        input: { ...vector.input, kind: vector.path.split('/')[0] },
    }));
}
