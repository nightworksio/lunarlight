// The vectors of `vectors/ip/`, each with the kind of case its directory says it is, which its
// answer reads as `kind`: the first directory, and the second below `range/`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('ip'), (path) => (path.startsWith('range/') ? 2 : 1));
}
