// The vectors of `vectors/units/`, each with the kind of case its directory says it is, which its
// answer reads as `kind`: the first, and the second below `duration/` and `rate/`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('units'), (path) =>
        path.startsWith('duration/') || path.startsWith('rate/') ? 2 : 1,
    );
}
