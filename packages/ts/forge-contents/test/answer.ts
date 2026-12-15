// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/contents.rs`.

import { answerWith } from '../../forge/test/answer.ts';
import type { Answer } from '../../tools/vectors.ts';
import { contents } from './family.ts';

/** The places a refusal names beside its kind: http's, of a header. */
export { places } from '../../forge/test/answer.ts';

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith({
    calls: contents.calls,
    flow: () => {
        throw new TypeError('the family names no call');
    },
    written: () => undefined,
});
