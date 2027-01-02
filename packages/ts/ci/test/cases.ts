// Every vector of `vectors/ci/` this package carries, the ID token, and what a job writes to its
// log, its outputs and its summary, each with the kind of case its first directory says it is,
// which its answer reads as `kind`. What a job's variables say of its run, workflows and the
// results service are the crate's, each directory marked so.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector this package answers, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('ci'));
}
