// The vectors of `vectors/version/` this package carries, `bump/`, `pattern/` and `message/`, each
// with the kind of case its first directory says it is, which its answer reads as `kind`. Reading
// versions in a scheme, ordering them and the step between two are the crate's alone.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** The directories this package answers. */
export const CARRIED: readonly string[] = ['bump/', 'pattern/', 'message/'];

/** Every vector this package answers, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(
        vectorsOf('version').filter(({ path }) =>
            CARRIED.some((carried) => path.startsWith(carried)),
        ),
    );
}
