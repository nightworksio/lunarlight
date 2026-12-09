// The vectors of `vectors/mail/`, each with the kind of case its directory says it is, which its
// answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return vectorsOf('mail').map((vector) => ({
        ...vector,
        // A provider's case is told by its first two directories, `vendors/request` or
        // `vendors/answer`.
        input: {
            ...vector.input,
            kind: vector.path
                .split('/')
                .slice(0, vector.path.startsWith('vendors/') ? 2 : 1)
                .join('/'),
        },
    }));
}
