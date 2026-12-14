// The vectors of `vectors/webauthn/`, each with the kind of case its first directory says it is,
// or its first two under `app-attest/`, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('webauthn'), (path) => (path.startsWith('app-attest/') ? 2 : 1));
}
