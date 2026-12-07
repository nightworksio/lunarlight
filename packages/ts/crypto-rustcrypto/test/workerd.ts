// The cases `tools/workerd.ts` runs inside workerd: the Ed25519 cases of `vectors/crypto/verify/`,
// which this package answers for the crypto package, as the Rust adapter answers them for the core
// crate. Each case carries its path in its input.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = ['verify/ed25519/', 'verify/eddsa'];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('crypto')
        .filter(({ path }) => OURS.some((part) => path.startsWith(part)))
        .map((vector) => ({ ...vector, input: { ...vector.input, case: vector.path } }));
}
