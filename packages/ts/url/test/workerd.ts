// The cases `tools/workerd.ts` runs inside workerd: the vectors, each with its kind, without the
// items some releases of the platform's `URL` read otherwise than the URL Standard does
// (`skipped.ts`). They are chosen in Node, so which they are does not hang on its release.
import type { Vector } from '../../tools/vectors.ts';
import { cases as every } from './cases.ts';
import { aceCase, parted } from './skipped.ts';

/** Every vector, its input holding its kind, and the items of ACE_HOST left out. */
export function cases(): Vector[] {
    return parted(every(), aceCase)[0];
}
