// The vectors of `vectors/xml/`, each with the kind of case its place says it is, which its answer
// reads as `kind`: its first two directories, as `html/tree`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('xml'), 2);
}
