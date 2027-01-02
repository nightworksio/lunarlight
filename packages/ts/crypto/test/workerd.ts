// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/crypto/` this package
// reads with its own code, as `CRYPTO_PARTS` in `tools/parts.ts` splits them with
// `crypto-rustcrypto`, which answers the signatures, the sealed values and the bundles, whose
// implementations are Rust's. The sealed box is marked as no TypeScript package's. Each case carries
// its path in its input, which says what it asks.
import { partOf } from '../../tools/files.ts';
import { CRYPTO_PARTS } from '../../tools/parts.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Each vector this package answers. */
export function cases(): Vector[] {
    return partOf('crypto', CRYPTO_PARTS, 'crypto').map((vector) => ({
        ...vector,
        input: { ...vector.input, case: vector.path },
    }));
}
