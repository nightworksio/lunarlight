// What a repository and an owner allow their workflows: the token's permissions, the actions that
// may run, and those selected.
//
// These are GitHub's Actions settings, read as GitHub's REST API answers them to a token that may
// administer the repository or the organization. A word GitHub adds is never read as allowing more
// than the words known: an unknown default permission reads as read-only, and an unknown policy of
// allowed actions as none known, its word kept.

import {
    type Forge,
    ForgeError,
    Get,
    type HttpRequest,
    Owner,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { get } from '@nightworksio/lunarlight-forge/family/ask';
import {
    flag,
    malformed,
    maybeFlag,
    maybeText,
    members,
    root,
    text,
    texts,
} from '@nightworksio/lunarlight-forge/family/read';

/** The word GitHub writes for a default token that may write. */
const WRITE = 'write';

/** The word GitHub writes for an organization whose repositories may run no workflow. */
const NO_REPOSITORY = 'none';

/**
 * The word GitHub writes for an organization whose selected repositories alone may run workflows.
 */
const SELECTED_REPOSITORIES = 'selected';

/** Where a repository's or an organization's Actions permissions are, below it. */
const PERMISSIONS = '/actions/permissions';

/** Where its actions selected are, below it. */
const SELECTED = '/actions/permissions/selected-actions';

/** What the token a repository's workflows are handed may do by default. */
export class WorkflowPermissions {
    readonly #writes: boolean;
    readonly #approves: boolean;

    private constructor(writes: boolean, approves: boolean) {
        this.#writes = writes;
        this.#approves = approves;
    }

    /** @internal */
    static of(writes: boolean, approves: boolean): WorkflowPermissions {
        return new WorkflowPermissions(writes, approves);
    }

    /**
     * Whether it may write the repository's contents and the rest a workflow's token may write,
     * where a workflow sets no permissions of its own; else it may only read them.
     */
    writes(): boolean {
        return this.#writes;
    }

    /** Whether it may approve a pull request, or ask for its changes. */
    approves(): boolean {
        return this.#approves;
    }
}

/**
 * Which actions a repository's or an organization's workflows may run: any; only those of the same
 * owner, or of its enterprise; or only those `SelectedActions` lists. Each as GitHub writes it.
 */
export type AllowedActions = 'all' | 'local_only' | 'selected';

/** Every policy, in the order Rust lists them. */
export const ALLOWED_ACTIONS: readonly AllowedActions[] = ['all', 'local_only', 'selected'];

/** What a repository's or an organization's Actions permissions hold. */
interface ActionsFields {
    readonly enabled: boolean;
    readonly selectedRepositories: boolean;
    readonly allowed: AllowedActions | undefined;
    readonly said: string | undefined;
    readonly shaPinningRequired: boolean;
}

/** Whether a repository's or an organization's workflows may run, and which actions. */
export class ActionsPermissions {
    readonly #of: ActionsFields;

    private constructor(fields: ActionsFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: ActionsFields): ActionsPermissions {
        return new ActionsPermissions(fields);
    }

    /**
     * Whether any workflow may run: a repository's, or one of the organization's repositories at
     * least.
     */
    enabled(): boolean {
        return this.#of.enabled;
    }

    /**
     * Whether only the repositories the organization selected may run workflows; never of a
     * repository.
     */
    selectedRepositories(): boolean {
        return this.#of.selectedRepositories;
    }

    /**
     * Which actions they may run, where GitHub names a policy known: none where it names none, as
     * where workflows may not run, or one past these, which `said` holds.
     */
    allowed(): AllowedActions | undefined {
        return this.#of.allowed;
    }

    /** The policy as GitHub named it, where it named one. */
    said(): string | undefined {
        return this.#of.said;
    }

    /** Whether an action must be named by a full commit sha to run. */
    shaPinningRequired(): boolean {
        return this.#of.shaPinningRequired;
    }
}

/** The actions a policy of `selected` lets run, beside those of the same owner. */
export class SelectedActions {
    readonly #githubOwned: boolean;
    readonly #verified: boolean;
    readonly #patterns: readonly string[];

    private constructor(githubOwned: boolean, verified: boolean, patterns: readonly string[]) {
        this.#githubOwned = githubOwned;
        this.#verified = verified;
        this.#patterns = patterns;
    }

    /** @internal */
    static of(
        githubOwned: boolean,
        verified: boolean,
        patterns: readonly string[],
    ): SelectedActions {
        return new SelectedActions(githubOwned, verified, patterns);
    }

    /** Whether GitHub's own actions may run, those of `actions` and `github`. */
    githubOwned(): boolean {
        return this.#githubOwned;
    }

    /** Whether the actions of creators GitHub verified may run. */
    verified(): boolean {
        return this.#verified;
    }

    /**
     * The patterns of the others that may run, such as `octo-org/*@v2`, a `!` before one that may
     * not, in the order GitHub lists them.
     */
    patterns(): readonly string[] {
        return this.#patterns;
    }
}

/** The default permissions `body` holds. */
function workflow(_: Forge, body: string): WorkflowPermissions {
    const found = members(root(body));
    return WorkflowPermissions.of(
        text(found, 'default_workflow_permissions') === WRITE,
        flag(found, 'can_approve_pull_request_reviews'),
    );
}

/**
 * The Actions permissions `body` holds: a repository's, which says whether it is `enabled`, or an
 * organization's, which says which of its repositories are.
 *
 * @throws {ForgeError} `malformed` where it says neither
 */
function actions(_: Forge, body: string): ActionsPermissions {
    const found = members(root(body));
    const enabled = maybeFlag(found, 'enabled');
    const repositories = maybeText(found, 'enabled_repositories');
    const said = maybeText(found, 'allowed_actions');
    const shaPinningRequired = flag(found, 'sha_pinning_required');
    let read: readonly [boolean, boolean];
    if (enabled !== undefined && repositories === undefined) {
        read = [enabled, false];
    } else if (enabled === undefined && repositories !== undefined) {
        read = [repositories !== NO_REPOSITORY, repositories === SELECTED_REPOSITORIES];
    } else {
        throw malformed();
    }
    return ActionsPermissions.of({
        enabled: read[0],
        selectedRepositories: read[1],
        allowed: ALLOWED_ACTIONS.find((allowed) => allowed === said),
        said,
        shaPinningRequired,
    });
}

/** The actions selected `body` holds. */
function selected(_: Forge, body: string): SelectedActions {
    const found = members(root(body));
    return SelectedActions.of(
        flag(found, 'github_owned_allowed'),
        flag(found, 'verified_allowed'),
        texts(found, 'patterns_allowed'),
    );
}

/**
 * The request reading `tail` below `below`: a repository on GitHub, or an organization there.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, and for a user, whose repositories each
 *   hold their own
 */
function settings(below: Repository | Owner, tail: string): HttpRequest {
    const user = below instanceof Owner && below.kind() !== 'organization';
    if (below.forge() !== 'github' || user) {
        throw new ForgeError('unsupported');
    }
    return get(below, tail);
}

/**
 * The flow that reads what the token `repository`'s workflows are handed may do by default: it, or
 * nothing where GitHub shows the token none.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo
 */
export function workflowPermissions(repository: Repository): Get<WorkflowPermissions> {
    return new Get('github', settings(repository, `${PERMISSIONS}/workflow`), workflow);
}

/**
 * The flow that reads whether the workflows of `below`, a repository or an organization's
 * repositories, may run, and which actions: it, or nothing where GitHub shows the token none.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, and for a user
 */
export function actionsPermissions(below: Repository | Owner): Get<ActionsPermissions> {
    return new Get('github', settings(below, PERMISSIONS), actions);
}

/**
 * The flow that reads the actions the policy of `selected` of `below`, a repository or an
 * organization, lets run: them, or nothing where GitHub shows the token none. GitHub refuses where
 * its policy is another.
 *
 * @throws {ForgeError} `unsupported` on GitLab and Forgejo, and for a user
 */
export function selectedActions(below: Repository | Owner): Get<SelectedActions> {
    return new Get('github', settings(below, SELECTED), selected);
}
