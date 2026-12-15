// The cases `tools/workerd.ts` runs inside workerd: the vectors of this family.
import { familyCases } from '../../forge/test/families.ts';
import type { Vector } from '../../tools/vectors.ts';
import { graphql } from './family.ts';

/** The vectors this package answers, each with what it does. */
export function cases(): Vector[] {
    return familyCases(graphql);
}
