// The cases `tools/workerd.ts` runs inside workerd: every case of `vectors/crypto/sign/`, `verify/`,
// `vapid/token/`, `x509/chain/`, `x509/make/`, `x509/issue/`, `pkcs12/`, `pkcs12-read/`, `drawn/`, `x5c/`, `hmac/` and `hmac-holds/`, and every case of the key agreement, the sealed values, the push messages and the coding, which this package answers
// for the crypto package, as the Rust adapter answers them for the core crate. Each case carries its
// path in its input.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = [
    'sign/',
    'verify/',
    'agree/',
    'agreement-public/',
    'seal/',
    'open/',
    'push-seal/',
    'push-open/',
    'coded-seal/',
    'coded-open/',
    'vapid/token/',
    'x509/chain/',
    'x509/make/',
    'x509/issue/',
    'pkcs12/',
    'pkcs12-read/',
    'drawn/',
    'x5c/',
    'hmac/',
    'hmac-holds/',
];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('crypto')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}
