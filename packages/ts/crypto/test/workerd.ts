// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/crypto/algorithm/`,
// `der/`, `der-tag/`, `der-write/`, `pem/`, `cose-key/`, `key/`, `ecdsa/`, `jwk-set/`, `jws/`, `claims/`, `jwt/`, `x509/read/`,
// `x509/list/`, `x509/points/`, `x509/names/`, `vapid/key/`,
// `vapid/subject/`, `parts/`, `digest/`, `hash/`, `bucket/`, `rollout/`, `jwk-write/`, `password/` and `coded-read/`. The cases of `sign/`, `verify/`,
// `x509/chain/`, `x509/make/`, `x509/issue/`, `pkcs12/`, `pkcs12-read/`, `drawn/`, `x5c/`, `vapid/token/`, `hmac/` and `hmac-holds/` are `crypto-rustcrypto`'s, and sealing is the ports',
// whose implementations are Rust's.
// Each case carries its path in its input, which says what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = [
    'algorithm/',
    'der/',
    'der-tag/',
    'der-write/',
    'pem/',
    'cose-key/',
    'key/',
    'ecdsa/',
    'jwk-set/',
    'jws/',
    'claims/',
    'jwt/',
    'x509/read/',
    'x509/list/',
    'x509/points/',
    'x509/names/',
    'vapid/key/',
    'vapid/subject/',
    'parts/',
    'digest/',
    'hash/',
    'bucket/',
    'rollout/',
    'jwk-write/',
    'password/',
    'coded-read/',
];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('crypto')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}
