// The vectors of `vectors/encoding/`, each with its kind, the two directories it is below, which
// `answer.ts` reads: for the test and for workerd alike.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, with its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('encoding'), 2);
}
