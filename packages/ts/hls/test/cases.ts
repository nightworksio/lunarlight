// The vectors of `vectors/hls/`, each with the kind of case its first directory says it is, which
// its answer reads as `kind`: `read`, `rewrite`, `every` or `value`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('hls'));
}
