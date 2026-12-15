// The family of calls this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: the calls of a repository's contents.

import type { Family } from '../../forge/test/families.ts';

/**
 * The calls of a repository's contents: the calls this package answers, and the words its vectors'
 * names hold.
 */
export const contents: Family = {
    name: 'contents',
    words: [
        '-details-',
        '-milestone',
        '-issue-counts-',
        '-group-issues-',
        '-in-milestone-',
        '-alerts-',
        '-packages-',
        '-images-',
        '-image-tag',
        '-directory-',
        '-raw-',
        '-file-at-',
    ],
    calls: [],
    done: false,
};
