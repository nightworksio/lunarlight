// The cases `tools/workerd.ts` runs inside workerd: every vector, with the file it names read here
// and handed in as its bytes, since a Worker reads no file. That Worker carries no module, so they
// are answered by this package's own reader.
import type { Vector } from '../../tools/vectors.ts';
import { held } from './files.ts';

/** Every vector, its file in its input. */
export function cases(): Vector[] {
    return held().vectors;
}
