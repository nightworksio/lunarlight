// The vectors of `vectors/cloudevents/`, each with the kind of case its first two directories say it
// is, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('cloudevents'), 2);
}
