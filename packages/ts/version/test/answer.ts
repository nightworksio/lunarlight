// What this package answers for a vector of `vectors/version/bump/`, whose shape is written at the
// head of `crates/lunarlight-version/tests/vectors.rs`. The kind of a case is its directory, which
// `cases.ts` hands over as `kind`.

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { readBump } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'bump': {
            const bump = readBump(text(fields(rest, ['title'])['title']));
            return bump === undefined ? null : { ...bump, from: bump.from ?? null };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
