// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/crypto/` this package
// answers for the crypto package, as `CRYPTO_PARTS` in `tools/parts.ts` splits them, the
// signatures, the key agreement, the sealed values, the push messages, the coding and the bundles,
// as the Rust adapter answers them for the core crate. Each case carries its path in its input.
import { partOf } from '../../tools/files.ts';
import { CRYPTO_PARTS } from '../../tools/parts.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Each vector this package answers. */
export function cases(): Vector[] {
    return partOf('crypto', CRYPTO_PARTS, 'crypto-rustcrypto').map((vector) => ({
        ...vector,
        input: { ...vector.input, case: vector.path },
    }));
}
