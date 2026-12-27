// The vectors of `vectors/schedule/`, each with the kind of case its first directory says it is,
// `cron/`, `fires/`, `interval/`, `quiet/`, `weekly/` or `instant/`, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('schedule'));
}
