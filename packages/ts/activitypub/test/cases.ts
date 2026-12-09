// Every vector of `vectors/activitypub/`, with the kind of case it is in its input. A case's kind is
// told by its first directory and, for WebFinger, NodeInfo and the outbox, its second, which the
// answer does not see.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its kind and its sort in its input. */
export function cases(): Vector[] {
    return kinded(vectorsOf('activitypub')).map((vector) => ({
        ...vector,
        input: { ...vector.input, sort: vector.path.split('/')[1] },
    }));
}
