// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/http/date/`,
// `retry-after/`, `structured/dictionary/`, `host/` and `resolve/`. The rest of the crate is
// Rust's alone. A case of `host/` carries its path in its input, which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = ['date/', 'retry-after/', 'structured/dictionary/', 'host/', 'resolve/'];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('http')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) =>
            vector.path.startsWith('host/')
                ? { ...vector, input: { ...vector.input, case: vector.path } }
                : vector,
        );
}
