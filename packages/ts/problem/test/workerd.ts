// The cases `tools/workerd.ts` runs inside workerd, since `vectors/problem` holds none: every line
// the Rust crate answered, with the digest of its answer.
import { readFileSync } from 'node:fs';

import type { Vector } from '../../tools/vectors.ts';
import { inputs } from './rust/inputs.ts';

/** Each line, and the digest of what the Rust crate made of it. */
export function cases(): Vector[] {
    const expected = JSON.parse(
        readFileSync(new URL('rust/expected.json', import.meta.url), 'utf8'),
    ) as string[];
    return inputs().map((line, at) => ({
        path: `problem/test/rust/expected.json#${at}`,
        input: { line },
        expect: { ok: expected[at] },
    }));
}
