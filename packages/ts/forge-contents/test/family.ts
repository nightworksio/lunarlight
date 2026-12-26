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
        '-confirmed-',
        '-raw-',
        '-file-at-',
        '-orphan-branch',
        '-write-files-',
    ],
    calls: [
        'details',
        'milestone_by_id',
        'group_milestones',
        'group_milestone',
        'group_milestones_relisted',
        'issue_counts',
        'group_issues',
        'in_milestone',
        'owner_alerts',
        'images',
        'image_tags',
        'image_tag',
        'directory',
        'confirmed_tree',
        'confirmed_directory',
        'raw',
        'file_at',
        'create_orphan_branch',
        'ensure_orphan_branch',
        'write_files',
    ],
    done: true,
};
