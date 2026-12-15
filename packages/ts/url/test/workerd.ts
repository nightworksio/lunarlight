// The cases `tools/workerd.ts` runs inside workerd: the vectors, each with its kind, without the
// items the platform's `URL` reads otherwise than the URL Standard does (`skipped.ts`).
import type { Vector } from '../../tools/vectors.ts';
import { cases as every } from './cases.ts';
import { answerable } from './skipped.ts';

/** Every vector, its input holding its kind, and the items the platform answers otherwise left out. */
export function cases(): Vector[] {
    return answerable(every())[0];
}
