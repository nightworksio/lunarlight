// A deployment made, or come to stand elsewhere, as a webhook delivers it.

import {
    Account,
    Deployment,
    type DeploymentState,
    DeploymentStatus,
    type Forge,
    type Moment,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import { fullSha } from '@nightworksio/lunarlight-forge/family/ask';
import {
    type Members,
    given,
    maybe,
    maybeText,
    members,
    needed,
    number,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import {
    type Told,
    HappenedIn,
    hookAtAny,
    hubRepository,
    hubTold,
    labProject,
} from './delivered.ts';

/** What GitLab names the tier of an environment production is. */
const PRODUCTION = 'production';

/**
 * The deployment GitLab's hook describes: the hook itself. It names the commit by a sha cut short
 * and by its page, whose URL ends with the whole of it.
 */
function labDeployment(found: Members, creator: Account | undefined): Deployment {
    const said = text(found, 'status');
    const page = maybeText(found, 'commit_url');
    const sha = page?.slice(page.lastIndexOf('/') + 1);
    const tier = given(maybeText(found, 'environment_tier'));
    return Deployment.of({
        id: number(found, 'deployment_id'),
        environment: text(found, 'environment'),
        production: tier === PRODUCTION,
        tier,
        reference: given(maybeText(found, 'ref')),
        sha: sha !== undefined && fullSha(sha) ? sha : undefined,
        shortSha: given(maybeText(found, 'short_sha')),
        commitTitle: given(maybeText(found, 'commit_title')),
        task: undefined,
        description: undefined,
        creator,
        state: [Deployment.stateOf('gitlab', said), said],
        environmentUrl: given(maybeText(found, 'environment_external_url')),
        logUrl: given(maybeText(found, 'deployable_url')),
        created: undefined,
        updated: hookAtAny(maybeText(found, 'status_changed_at')),
    });
}

/**
 * A deployment event: GitHub's `deployment`, which says one was made, and `deployment_status`,
 * which says what it came to, and GitLab's `Deployment Hook`, which says both. Forgejo has no
 * deployments.
 */
export class DeploymentEvent extends HappenedIn {
    readonly #deployment: Deployment;
    readonly #status: DeploymentStatus | undefined;

    private constructor(
        source: RepositoryInfo,
        told: Told,
        deployment: Deployment,
        status: DeploymentStatus | undefined,
    ) {
        super(source, told);
        this.#deployment = deployment;
        this.#status = status;
    }

    /**
     * The deployment event `forge` sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): DeploymentEvent {
        const found = members(node);
        if (forge === 'gitlab') {
            const creator = Account.maybe(forge, maybe(found, 'user'));
            // Who approved it or rejected it, where the event is of that.
            const approver = Account.maybe(forge, maybe(found, 'approver'));
            const deployment = labDeployment(found, creator);
            const told = { said: text(found, 'status'), actor: approver ?? creator };
            return new DeploymentEvent(labProject(found), told, deployment, undefined);
        }
        const status = maybe(found, 'deployment_status');
        return new DeploymentEvent(
            hubRepository(forge, found),
            hubTold(forge, found),
            Deployment.read(forge, needed(found, 'deployment')),
            status === undefined ? undefined : DeploymentStatus.read(forge, status),
        );
    }

    /**
     * The deployment. GitLab's hook names it with where it stands, and not when it was made.
     */
    deployment(): Deployment {
        return this.#deployment;
    }

    /** The status it was given, on GitHub, where the event is of one. */
    status(): DeploymentStatus | undefined {
        return this.#status;
    }

    /**
     * Where it came to stand: GitHub's status of it, and GitLab's own. None where GitHub says it
     * was made. An approval GitLab tells, `approved` or `rejected`, is `other`, as it moves nothing
     * yet.
     */
    state(): DeploymentState | undefined {
        return this.#status === undefined ? this.#deployment.state() : this.#status.state();
    }

    /** When it came to stand so, or was made, where the forge says. */
    changed(): Moment | undefined {
        return this.#status?.created() ?? this.#deployment.updated();
    }
}
