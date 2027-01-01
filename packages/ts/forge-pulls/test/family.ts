// The family of calls this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: the calls of pull requests and the merge queue.

import type { Family } from '../../forge/test/families.ts';

/**
 * The calls of pull requests and the merge queue: the calls this package answers, and the words
 * its vectors' names hold.
 */
export const pulls: Family = {
    name: 'pulls',
    words: [
        '-pull-',
        '-pulls-',
        '-merge-',
        '-update-branch-',
        '-approve-',
        '-reviews-',
        '-label-events-',
        '-comments-',
        '-pushes-',
        '-trains-',
        '-car-',
        '-enqueue-',
        '-dequeue-',
        '-queue-',
        '-open-pulls-',
    ],
    calls: [
        'pull_detailed',
        'pulls_into',
        'pulls_from',
        'keep_pull',
        'comments',
        'label_events',
        'pushes',
        'pull_commits',
        'reviews',
        'approve',
        'merge',
        'update_branch',
        'enqueue_with_node',
        'dequeue_with_node',
        'merge_trains',
        'car',
        'counted_queue',
        'in_merge_queue',
        'graphql_takes',
        'open_pulls',
    ],
    done: true,
};
