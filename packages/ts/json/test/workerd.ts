// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/json/parse/`, `quoted/`,
// `pointer/`, `compact/`, `indented/` and `duration/`. Editing a document and its canonical form
// are the Rust crate's alone.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('json').filter(({ path }) =>
        ['parse/', 'quoted/', 'pointer/', 'compact/', 'indented/', 'duration/'].some((part) =>
            path.startsWith(part),
        ),
    );
}
