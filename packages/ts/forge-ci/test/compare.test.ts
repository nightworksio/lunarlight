import { Api } from '@nightworksio/lunarlight-forge';
import { expect, test } from 'vitest';

import { Compared, MOST_GITHUB_FILES, changedFiles } from '../src/index.ts';

test('a head is ahead, behind, diverged or identical by both of its counts', () => {
    const status = (ahead: number, behind: number | undefined) =>
        new Compared(ahead, behind).status();
    expect([status(2, 0), status(0, 3), status(2, 3), status(0, 0), status(2, undefined)]).toEqual([
        'ahead',
        'behind',
        'diverged',
        'identical',
        undefined,
    ]);
});

test('as many files as GitHub lists are never all a pull request changes', () => {
    const file = { filename: 'a', status: 'added' };
    const whole = (api: Api, count: number) => {
        const listing = changedFiles(api.repository('a/b'), 3);
        listing.start();
        // A `Link` that names no next ends the listing, however full the page is.
        const step = listing.answer({
            status: 200,
            headers: [['Link', '<https://api.github.com/x>; rel="prev"']],
            body: JSON.stringify(Array.from({ length: count }, () => file)),
        });
        return step.act === 'done' && step.found?.whole();
    };
    const github = Api.github();
    const wide = github.limits(github.readWithin().items(4_000));
    expect(whole(wide, MOST_GITHUB_FILES)).toBe(false);
    expect(whole(wide, MOST_GITHUB_FILES - 1)).toBe(true);
    const forgejo = Api.codeberg();
    expect(whole(forgejo.limits(forgejo.readWithin().items(4_000)), MOST_GITHUB_FILES)).toBe(true);
});
