// The family of calls this package answers among the vectors of `vectors/forge/`, as the core's
// `test/families.ts` reads it: the calls of administration and owners.

import type { Family } from '../../forge/test/families.ts';

/**
 * The calls of administration and owners: the calls this package answers, and the words its
 * vectors' names hold.
 */
export const admin: Family = {
    name: 'admin',
    words: [
        '-installations-',
        '-app-by-slug-',
        '-secret',
        '-hooks-',
        '-hook-',
        '-integrations-',
        '-token-self-',
        '-identity',
        '-login-',
        '-variables-',
        '-variable-',
        '-permission-',
        '-user-id-',
        '-teams-',
        '-team-members-',
        '-namespace-',
        '-workflow-permissions-',
        '-actions-permissions-',
        '-selected-actions-',
        '-repositories-',
        '-custom-properties-',
    ],
    calls: [
        'installations',
        'user_installations',
        'app_by_slug',
        'namespace',
        'own_access',
        'permission',
        'member_access',
        'user_id',
        'token_self',
        'identity',
        'login',
        'workflow_permissions',
        'actions_permissions',
        'selected_actions',
        'teams',
        'team_members',
        'ordered_repositories',
        'repositories_by_rest',
        'custom_properties',
        'relisted_repositories',
        'hooks',
        'integrations',
        'hook_config',
        'create_hook',
        'secret_key',
        'secret',
        'secrets',
        'put_sealed_secret',
        'put_secret',
        'counted_variables',
        'dated_variable',
    ],
    done: true,
};
