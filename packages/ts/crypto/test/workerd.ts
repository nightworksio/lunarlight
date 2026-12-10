// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/crypto/algorithm/`,
// `der/`, `cose-key/`, `key/`, `ecdsa/`, `jwk-set/`, `jws/`, `claims/`, `vapid/key/`, `vapid/subject/`, `parts/`, `digest/`,
// `bucket/` and `rollout/`. The cases of `sign/`,
// `verify/` and `vapid/token/` are `crypto-rustcrypto`'s, and sealing is the ports', whose
// implementations are Rust's.
// Each case carries its path in its input, which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = [
    'algorithm/',
    'der/',
    'cose-key/',
    'key/',
    'ecdsa/',
    'jwk-set/',
    'jws/',
    'claims/',
    'vapid/key/',
    'vapid/subject/',
    'parts/',
    'digest/',
    'bucket/',
    'rollout/',
];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('crypto')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}
