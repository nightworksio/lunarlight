// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/crypto/algorithm/`,
// `key/`, `ecdsa/`, `jwk-set/` and `jws/`. The Ed25519 cases of `verify/` are `crypto-rustcrypto`'s, and signing,
// sealing and every other check of a signature are the ports', whose implementations are Rust's.
// Each case carries its path in its input, which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = ['algorithm/', 'key/', 'ecdsa/', 'jwk-set/', 'jws/'];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('crypto')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}
