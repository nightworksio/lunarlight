// A list of as many commits as GitHub lists at the most says nothing of more where another forge
// answers it, which says how many there are.
import { Api, type HttpResponse, type Listed } from '@nightworksio/lunarlight-forge';
import { expect, test } from 'vitest';

import { driven } from '../../tools/flows.ts';
import { GITHUB_MOST_PULL_COMMITS, pullCommits } from '../src/index.ts';

test('as many commits as GitHub lists are all of a merge request that has as many', () => {
    const gitlab = Api.gitlab();
    const wide = gitlab.limits(gitlab.readWithin().items(400)).repository('acme/app');
    const whole = (count: number, total: number): boolean => {
        const answered: HttpResponse = {
            status: 200,
            // A `Link` that names no next ends the listing, however full the page is.
            headers: [
                ['X-Total', String(total)],
                ['Link', '<https://gitlab.com/x>; rel="first"'],
            ],
            body: JSON.stringify(Array.from({ length: count }, () => ({ id: 'c', message: 'm' }))),
        };
        const { came } = driven(pullCommits(wide, 5), [answered][Symbol.iterator]());
        return (came as { found: Listed<unknown> }).found.whole();
    };
    expect(whole(GITHUB_MOST_PULL_COMMITS, GITHUB_MOST_PULL_COMMITS)).toBe(true);
    expect(whole(GITHUB_MOST_PULL_COMMITS, GITHUB_MOST_PULL_COMMITS + 1)).toBe(false);
});
