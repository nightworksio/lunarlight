// The vectors of `vectors/ci/` this package carries, `id-token/`, each with the kind of case its first
// directory says it is, which its answer reads as `kind`. What a job's variables say of its run, the
// log and the summary, workflows and the results service are the crate's, and a workflow the PHP
// package's too.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** The directories this package answers. */
export const CARRIED: readonly string[] = ['id-token/'];

/** Every vector this package answers, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(
        vectorsOf('ci').filter(({ path }) => CARRIED.some((carried) => path.startsWith(carried))),
    );
}
