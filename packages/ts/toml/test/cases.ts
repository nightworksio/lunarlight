// The vectors of `vectors/toml/`, each with the kind of case its first directory says it is, or
// below `where/` its first two, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('toml'), (path) => (path.startsWith('where/') ? 2 : 1));
}
