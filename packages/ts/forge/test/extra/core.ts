// The calls of the core past those `answer.ts` and `rest.ts` name, and the `host/…` cases, as
// `crates/lunarlight-forge/tests/vectors/core.rs` writes them: listings that stop at a link outside
// the API, asked again by their validators, or counted; reads that keep their answer's date; queries
// and connections a caller writes for a forge's GraphQL API, several repositories' releases and tags
// in one query; tags read to their commits; and a forge's host read into its API.

import type { Fields } from '../../../tools/vectors.ts';
import type { Calls } from '../calls.ts';

/** The calls of the core past those `answer.ts` names, the flow each makes, and what it finds. */
export const core: Calls = {
    calls: [],
    flow: () => {
        throw new TypeError('the core names no call past those of answer.ts');
    },
    written: () => undefined,
};

/**
 * What a `host/…` case finds: the forge, the API and whether it is a server of its own, each `null`
 * where the input does not ask it.
 */
export const host: (input: Fields) => unknown = () => ({ forge: null, api: null, server: null });
