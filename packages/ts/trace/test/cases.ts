// Every vector of `vectors/trace/`, each with the kind of case its place says it is, which its answer
// reads as `kind`: its first directory, and the one below it for an export or an answer, which names
// its encoding.
import { vectorsOf } from '../../tools/files.ts';
import { type Vector, kinded } from '../../tools/vectors.ts';

/** Every vector, its input holding its kind. */
export function cases(): Vector[] {
    return kinded(vectorsOf('trace'), depth);
}

/** How many directories of a vector's place name its kind: its first, and the one below it for an export or an answer. */
function depth(path: string): number {
    return /^(traces|metrics|logs|answers)\//u.test(path) ? 2 : 1;
}
