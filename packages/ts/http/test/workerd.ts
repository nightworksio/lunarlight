// The cases `tools/workerd.ts` runs inside workerd: the vectors of `vectors/http/date/`,
// `retry-after/` and `structured/dictionary/`. The rest of the crate is Rust's alone.
import { vectorsOf } from '../../tools/files.ts';
import type { Vector } from '../../tools/vectors.ts';

const OURS = ['date/', 'retry-after/', 'structured/dictionary/'];

/** Each vector this package answers. */
export function cases(): Vector[] {
    return vectorsOf('http').filter(({ path }) => OURS.some((part) => path.startsWith(part)));
}
