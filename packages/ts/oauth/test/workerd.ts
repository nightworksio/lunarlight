// The cases `tools/workerd.ts` runs inside workerd: every vector of `vectors/oauth/`, each with its
// case's path in its input, since the directories a case is in say what it asks.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';
import { withCases } from './answer.ts';

/** Each vector, with its path in its input. */
export function cases(): Vector[] {
    return withCases(vectorsOf('oauth'));
}
