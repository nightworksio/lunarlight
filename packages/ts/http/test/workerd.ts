// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/http/date/`,
// `retry-after/`, `structured/dictionary/`, `host/`, `resolve/`, `base/`, `rate-limit/`, `link/`,
// `percent/`, `media/` and `cookie/`. The rest of the crate is Rust's alone. A case of `host/`,
// `base/`, `rate-limit/`, `link/`, `percent/`, `media/` or `cookie/` carries its path in its input,
// which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = [
    'date/',
    'retry-after/',
    'structured/dictionary/',
    'host/',
    'resolve/',
    'base/',
    'rate-limit/',
    'link/',
    'percent/',
    'media/',
    'cookie/',
];

/** The cases whose input alone does not say what they ask. */
const NAMED = ['host/', 'base/', 'rate-limit/', 'link/', 'percent/', 'media/', 'cookie/'];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('http')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) =>
            NAMED.some((part) => vector.path.startsWith(part))
                ? { ...vector, input: { ...vector.input, case: vector.path } }
                : vector,
        );
}
