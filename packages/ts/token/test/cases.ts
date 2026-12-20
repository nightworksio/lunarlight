// The vectors of `vectors/token/`, each with the kind of case its first directory says it is, which
// its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    // A code's case is of the kind its first two directories say, as `code/mint`, and so is a
    // TOTP case's, as `totp/check`.
    return kinded(vectorsOf('token'), (path) =>
        path.startsWith('code/') || path.startsWith('totp/') ? 2 : 1,
    );
}
