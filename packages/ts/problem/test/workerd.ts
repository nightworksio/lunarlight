// The cases `tools/workerd.ts` runs inside workerd: every vector of `vectors/problem/`.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Each vector. */
export function cases(): Vector[] {
    return vectorsOf('problem');
}
