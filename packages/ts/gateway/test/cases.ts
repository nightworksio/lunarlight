// The vectors of `vectors/gateway/`, each with the platform its first directory names, which its
// answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its platform. */
export function cases(): Vector[] {
    return kinded(vectorsOf('gateway'));
}
