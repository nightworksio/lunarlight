// The family of calls this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: a caller's own GraphQL queries, connections and batches.

import type { Family } from '../../forge/test/families.ts';

/**
 * A caller's own GraphQL queries, connections and batches: the calls this package answers, and the
 * words its vectors' names hold.
 */
export const graphql: Family = {
    name: 'graphql',
    words: ['-graphql-', '-connection-', '-batch-'],
    calls: [
        'graphql',
        'connection',
        'batch',
        'texts',
        'read_files',
        'commit_files_graphed',
        'commit_at',
        'replace_tree',
        'found_branch',
        'tags_newest_first',
    ],
    done: true,
};
