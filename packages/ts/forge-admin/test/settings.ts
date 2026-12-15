// The calls of GitHub's workflow and Actions permissions, a repository's and an organization's.

import type { Flow, Repository } from '../../forge/src/index.ts';
import type { Calls } from '../../forge/test/calls.ts';
import {
    type ActionsPermissions,
    type SelectedActions,
    type WorkflowPermissions,
    actionsPermissions,
    selectedActions,
    workflowPermissions,
} from '../src/index.ts';
import { got, ownerOf, written } from './shown.ts';

/** A workflow's default permissions, as a vector writes them. */
function workflow(found: WorkflowPermissions): unknown {
    return { writes: found.writes(), approves: found.approves() };
}

/** Actions permissions, as a vector writes them. */
function actions(found: ActionsPermissions): unknown {
    return {
        enabled: found.enabled(),
        selected_repositories: found.selectedRepositories(),
        allowed: found.allowed() ?? null,
        said: found.said() ?? null,
        sha_pinning_required: found.shaPinningRequired(),
    };
}

/** The actions selected, as a vector writes them. */
function selected(found: SelectedActions): unknown {
    return {
        github_owned: found.githubOwned(),
        verified: found.verified(),
        patterns: found.patterns(),
    };
}

/** The flow the call `name` makes of `value` on `asked`. */
function flow(asked: Repository, name: string, value: unknown): Flow<unknown> {
    const below = ownerOf(asked, value) ?? asked;
    switch (name) {
        case 'workflow_permissions':
            return got(workflowPermissions(asked), workflow);
        case 'actions_permissions':
            return got(actionsPermissions(below), actions);
        default:
            return got(selectedActions(below), selected);
    }
}

/** The calls of workflow and Actions permissions. */
export const settings: Calls = {
    calls: ['workflow_permissions', 'actions_permissions', 'selected_actions'],
    flow,
    written,
};
