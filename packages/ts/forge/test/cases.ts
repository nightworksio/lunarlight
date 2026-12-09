// The vectors of `vectors/forge/`, each with what it does, which its first directory names and its
// answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding what it does. */
export function cases(): Vector[] {
    return kinded(vectorsOf('forge'));
}
