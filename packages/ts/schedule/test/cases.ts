// The vectors of `vectors/schedule/`, each with the kind of case its first directory says it is,
// `cron/`, `fires/` or `quiet/`, which its answer reads as `kind`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return vectorsOf('schedule').map((vector) => ({
        ...vector,
        input: { ...vector.input, kind: vector.path.split('/')[0] },
    }));
}
