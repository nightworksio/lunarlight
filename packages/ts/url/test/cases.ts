// The vectors of `vectors/url/`, each with the kind of case its directories say it is, which its
// answer reads as `kind`: the first two below `wpt/`, and the first otherwise.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('url'), (path) => (path.startsWith('wpt/') ? 2 : 1));
}
