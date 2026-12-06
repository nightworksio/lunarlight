// The cases `tools/workerd.ts` runs inside workerd. This package reads with the wasm module alone,
// and that Worker carries no module, so it runs none: `bindings/wasm/vectors.sh --workerd` runs every
// statement vector inside workerd through the module.
import type { Vector } from '../../tools/vectors.ts';

/** No case, as the module is what reads. */
export function cases(): Vector[] {
    return [];
}
