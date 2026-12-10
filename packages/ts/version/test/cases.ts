// The vectors of `vectors/version/` this package carries, `bump/` and `message/`, each with the kind of case its
// first directory says it is, which its answer reads as `kind`. Reading versions, ordering them
// and the size of a step are the crate's alone.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** The directories this package answers. */
export const CARRIED: readonly string[] = ['bump/', 'message/'];

/** Every vector this package answers, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(
        vectorsOf('version').filter(({ path }) =>
            CARRIED.some((carried) => path.startsWith(carried)),
        ),
    );
}
