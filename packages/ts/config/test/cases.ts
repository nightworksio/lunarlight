// The vectors of `vectors/config/`, each with the kind of case its first two directories say it
// is, or below `where/` its first three, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('config'), (path) => (path.startsWith('where/') ? 3 : 2));
}
