// The vectors of `vectors/jsonld/`, each with the kind of case its place says it is, which its
// answer reads as `kind`: its first directory, or its first two under `duration/`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('jsonld'), (path) => (path.startsWith('duration/') ? 2 : 1));
}
