// What this package answers for a vector of `vectors/forge/` whose call is of its family, through
// the core's runner: the shapes are written at the head of `crates/lunarlight-forge/tests/vectors.rs`,
// and each call's in `crates/lunarlight-forge/tests/vectors/admin.rs`.

import { answerWith } from '../../forge/test/answer.ts';
import type { HttpRequest } from '../../forge/src/index.ts';
import type { Answer } from '../../tools/vectors.ts';
import { access } from './access.ts';
import { apps } from './apps.ts';
import { hookCalls } from './hooks.ts';
import { repositories } from './repositories.ts';
import { secretCalls } from './secrets.ts';
import { settings } from './settings.ts';
import { teamCalls } from './teams.ts';

/** The places a refusal names beside its kind, as the core's runner names them. */
export { places } from '../../forge/test/answer.ts';

/** What this package answers for `input`, by what it does. */
export const answer: Answer = answerWith(
    apps,
    access,
    settings,
    teamCalls,
    repositories,
    hookCalls,
    secretCalls,
);

/** Each of `requests` by its method and its URL, as the tests compare where they were sent. */
export function urls(requests: readonly HttpRequest[]): string[] {
    return requests.map((request) => `${request.method} ${request.url.expose()}`);
}
