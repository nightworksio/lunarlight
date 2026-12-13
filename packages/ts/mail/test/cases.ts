// The vectors of `vectors/mail/`, each with the kind of case its directory says it is, which its
// answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    // A provider's case is told by its first two directories, `vendors/request`,
    // `vendors/answer` or `vendors/turn`.
    return kinded(vectorsOf('mail'), (path) => (path.startsWith('vendors/') ? 2 : 1));
}
