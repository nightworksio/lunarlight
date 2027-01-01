// A repository's deployments, and the states each reached: GitHub's deployments with their
// statuses, and GitLab's. Forgejo has none.

import type { Node } from '@nightworksio/lunarlight-json';

import { Account, type Page } from './account.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { numbered, queried } from './names.ts';
import {
    atAny,
    given,
    items,
    maybe,
    maybeFlag,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/**
 * The environment GitHub takes as production where a deployment says nothing of it, as its API's
 * `production_environment` does.
 */
const PRODUCTION = 'production';

/**
 * Where a deployment stands, as every forge's states are read into one: waiting for its turn
 * (`queued`: GitHub's `queued`, GitLab's `created`); made, and not yet started (`pending`, on
 * GitHub); waiting for a person to let it go on (`waiting`: GitHub's `waiting`, GitLab's
 * `blocked`); running (`in_progress`: GitHub's `in_progress`, GitLab's `running`); done, and it
 * succeeded (`success`); done, and it failed (`failure`: GitHub's `failure`, GitLab's `failed`);
 * it could not run (`error`, on GitHub); replaced by a later deployment to its environment
 * (`inactive`, on GitHub); cancelled (`cancelled`, GitLab's `canceled`); skipped (`skipped`, on
 * GitLab); or a state not read here, which the forge's own word names (`other`).
 */
export type DeploymentState =
    | 'queued'
    | 'pending'
    | 'waiting'
    | 'in_progress'
    | 'success'
    | 'failure'
    | 'error'
    | 'inactive'
    | 'cancelled'
    | 'skipped'
    | 'other';

/** Every state, in the order Rust lists them. */
export const DEPLOYMENT_STATES: readonly DeploymentState[] = [
    'queued',
    'pending',
    'waiting',
    'in_progress',
    'success',
    'failure',
    'error',
    'inactive',
    'cancelled',
    'skipped',
    'other',
];

/** GitHub's words for the states it names its own way, each the state's name. */
const GITHUB_STATES: readonly DeploymentState[] = [
    'queued',
    'pending',
    'waiting',
    'in_progress',
    'success',
    'failure',
    'error',
    'inactive',
];

/** GitLab's words for the states, each with the state it names. */
const GITLAB_STATES: ReadonlyMap<string, DeploymentState> = new Map<string, DeploymentState>([
    ['created', 'queued'],
    ['blocked', 'waiting'],
    ['running', 'in_progress'],
    ['success', 'success'],
    ['failed', 'failure'],
    ['canceled', 'cancelled'],
    ['skipped', 'skipped'],
]);

/** The state `forge` names `said`: GitLab's or GitHub's, as Forgejo has no deployments. */
function stateNamed(forge: Forge, said: string): DeploymentState {
    const named =
        forge === 'gitlab'
            ? GITLAB_STATES.get(said)
            : GITHUB_STATES.find((state) => state === said);
    return named ?? 'other';
}

/** What a deployment holds. */
export interface DeploymentFields {
    readonly id: number;
    readonly environment: string;
    readonly production: boolean;
    readonly tier: string | undefined;
    readonly reference: string | undefined;
    readonly sha: string | undefined;
    readonly shortSha: string | undefined;
    readonly commitTitle: string | undefined;
    readonly task: string | undefined;
    readonly description: string | undefined;
    readonly creator: Account | undefined;
    readonly state: readonly [DeploymentState, string] | undefined;
    readonly environmentUrl: string | undefined;
    readonly logUrl: string | undefined;
    readonly created: Moment | undefined;
    readonly updated: Moment | undefined;
}

/** A deployment, as GitHub and GitLab describe it. */
export class Deployment {
    readonly #of: DeploymentFields;

    private constructor(fields: DeploymentFields) {
        this.#of = fields;
    }

    /** The deployment that holds `fields`. */
    static of(fields: DeploymentFields): Deployment {
        return new Deployment(fields);
    }

    /** The state `forge` names `said`. */
    static stateOf(forge: Forge, said: string): DeploymentState {
        return stateNamed(forge, said);
    }

    /** The deployment `node` describes, as `forge` writes one. */
    static read(forge: Forge, node: Node): Deployment {
        return new Deployment(forge === 'gitlab' ? labDeployment(node) : hubDeployment(node));
    }

    /** Its id, which its statuses are asked by. */
    id(): number {
        return this.#of.id;
    }

    /** The name of the environment it went to. */
    environment(): string {
        return this.#of.environment;
    }

    /**
     * Whether it went to production: GitHub's `production_environment`, which GitHub takes as an
     * environment named `production` where it is not set, and GitLab's environment of the
     * `production` tier.
     */
    production(): boolean {
        return this.#of.production;
    }

    /**
     * The tier of the environment, in GitLab's own word: `production`, `staging`, `testing`,
     * `development` or `other`. GitHub has none.
     */
    tier(): string | undefined {
        return this.#of.tier;
    }

    /** The branch, the tag or the sha it deployed, as it was asked for. */
    reference(): string | undefined {
        return this.#of.reference;
    }

    /** The sha of the commit it deployed. */
    sha(): string | undefined {
        return this.#of.sha;
    }

    /**
     * The start of that commit's sha, as GitLab's hook names it: what there is of the commit where
     * the hook names no page of it, and {@link Deployment.sha} says nothing. It is to be shown, and
     * is no name of one commit to ask a forge for.
     */
    shortSha(): string | undefined {
        return this.#of.shortSha;
    }

    /** The first line of that commit's message, as GitLab's hook names it. */
    commitTitle(): string | undefined {
        return this.#of.commitTitle;
    }

    /** What it was asked to do, on GitHub, such as `deploy`. */
    task(): string | undefined {
        return this.#of.task;
    }

    /** What it says of itself, on GitHub. */
    description(): string | undefined {
        return this.#of.description;
    }

    /** Who made it, where the forge names them. */
    creator(): Account | undefined {
        return this.#of.creator;
    }

    /**
     * Where it stands, on GitLab, which keeps one status on it; GitHub keeps its states as statuses
     * of their own, which {@link Repository.deploymentStatuses} lists.
     */
    state(): DeploymentState | undefined {
        return this.#of.state?.[0];
    }

    /** The forge's own word for where it stands, which {@link Deployment.state} reads. */
    said(): string | undefined {
        return this.#of.state?.[1];
    }

    /** Where the environment it went to is reached, on GitLab. */
    environmentUrl(): string | undefined {
        return this.#of.environmentUrl;
    }

    /** The page of the job that ran it, on GitLab. */
    logUrl(): string | undefined {
        return this.#of.logUrl;
    }

    /** When it was made. */
    created(): Moment | undefined {
        return this.#of.created;
    }

    /** When it last changed. */
    updated(): Moment | undefined {
        return this.#of.updated;
    }
}

/** A deployment, as GitHub describes it. */
function hubDeployment(node: Node): DeploymentFields {
    const found = members(node);
    const read = {
        id: number(found, 'id'),
        environment: text(found, 'environment'),
        production: maybeFlag(found, 'production_environment'),
        reference: maybeText(found, 'ref'),
        sha: maybeText(found, 'sha'),
        task: maybeText(found, 'task'),
        description: maybeText(found, 'description'),
        creator: Account.maybe('github', maybe(found, 'creator')),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
    };
    return {
        id: read.id,
        environment: read.environment,
        production: read.production ?? read.environment === PRODUCTION,
        tier: undefined,
        reference: given(read.reference),
        sha: given(read.sha),
        shortSha: undefined,
        commitTitle: undefined,
        task: given(read.task),
        description: given(read.description),
        creator: read.creator,
        state: undefined,
        environmentUrl: undefined,
        logUrl: undefined,
        created: atAny(read.created),
        updated: atAny(read.updated),
    };
}

/** A deployment, as GitLab describes it. */
function labDeployment(node: Node): DeploymentFields {
    const found = members(node);
    const environment = members(needed(found, 'environment'));
    const deployable = maybe(found, 'deployable');
    const read = {
        id: number(found, 'id'),
        status: text(found, 'status'),
        reference: maybeText(found, 'ref'),
        sha: maybeText(found, 'sha'),
        user: Account.maybe('gitlab', maybe(found, 'user')),
        name: text(environment, 'name'),
        tier: maybeText(environment, 'tier'),
        url: maybeText(environment, 'external_url'),
        log: deployable === undefined ? undefined : maybeText(members(deployable), 'web_url'),
        created: maybeText(found, 'created_at'),
        updated: maybeText(found, 'updated_at'),
    };
    return {
        id: read.id,
        environment: read.name,
        production: read.tier === PRODUCTION,
        tier: given(read.tier),
        reference: given(read.reference),
        sha: given(read.sha),
        shortSha: undefined,
        commitTitle: undefined,
        task: undefined,
        description: undefined,
        creator: read.user,
        state: [stateNamed('gitlab', read.status), read.status],
        environmentUrl: given(read.url),
        logUrl: given(read.log),
        created: atAny(read.created),
        updated: atAny(read.updated),
    };
}

/** What a deployment's status holds. */
interface StatusFields {
    readonly id: number;
    readonly state: DeploymentState;
    readonly said: string;
    readonly description: string | undefined;
    readonly environmentUrl: string | undefined;
    readonly logUrl: string | undefined;
    readonly creator: Account | undefined;
    readonly created: Moment | undefined;
}

/** One state a GitHub deployment reached. */
export class DeploymentStatus {
    readonly #of: StatusFields;

    private constructor(fields: StatusFields) {
        this.#of = fields;
    }

    /** The status `node` describes, as GitHub writes one. */
    static read(forge: Forge, node: Node): DeploymentStatus {
        const found = members(node);
        const read = {
            id: number(found, 'id'),
            state: text(found, 'state'),
            description: maybeText(found, 'description'),
            environmentUrl: maybeText(found, 'environment_url'),
            logUrl: maybeText(found, 'log_url'),
            targetUrl: maybeText(found, 'target_url'),
            creator: Account.maybe(forge, maybe(found, 'creator')),
            created: maybeText(found, 'created_at'),
        };
        return new DeploymentStatus({
            id: read.id,
            state: stateNamed(forge, read.state),
            said: read.state,
            description: given(read.description),
            environmentUrl: given(read.environmentUrl),
            logUrl: given(read.logUrl) ?? given(read.targetUrl),
            creator: read.creator,
            created: atAny(read.created),
        });
    }

    /** Its id. */
    id(): number {
        return this.#of.id;
    }

    /** The state it says the deployment reached. */
    state(): DeploymentState {
        return this.#of.state;
    }

    /** GitHub's own word for the state, which {@link DeploymentStatus.state} reads. */
    said(): string {
        return this.#of.said;
    }

    /** What it says of the deployment, where it says anything. */
    description(): string | undefined {
        return this.#of.description;
    }

    /** Where the environment is reached, where it names it. */
    environmentUrl(): string | undefined {
        return this.#of.environmentUrl;
    }

    /**
     * Where the deployment's output is, its `log_url`, or else its `target_url`, which GitHub names
     * the same page by in older statuses.
     */
    logUrl(): string | undefined {
        return this.#of.logUrl;
    }

    /** Who set it, where GitHub names them. */
    creator(): Account | undefined {
        return this.#of.creator;
    }

    /** When it was set. */
    created(): Moment | undefined {
        return this.#of.created;
    }
}

/** The deployments one page of `forge`'s lists, and how many. */
function page(forge: Forge, body: string): Page<Deployment> {
    const listed = items(root(body));
    return [listed.map((node) => Deployment.read(forge, node)), listed.length];
}

/** The statuses one page of GitHub's lists, and how many. */
function statuses(forge: Forge, body: string): Page<DeploymentStatus> {
    const listed = items(root(body));
    return [listed.map((node) => DeploymentStatus.read(forge, node)), listed.length];
}

/**
 * The flow that lists `repository`'s deployments, to `environment` alone where it names one.
 *
 * @internal
 */
export function deployments(repository: Repository, environment?: string): Listing<Deployment> {
    const forge = repository.forge();
    if (forge === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    const size = String(repository.api().readWithin().pageOn(forge));
    let tail =
        forge === 'github'
            ? `/deployments?per_page=${size}`
            : `/deployments?order_by=id&sort=desc&per_page=${size}`;
    if (environment !== undefined) {
        tail += `&environment=${queried(environment)}`;
    }
    return new Listing(repository.api(), repository.url() + tail, page);
}

/**
 * The flow that lists the statuses of `repository`'s GitHub deployment `id`.
 *
 * @internal
 */
export function deploymentStatuses(repository: Repository, id: number): Listing<DeploymentStatus> {
    const named = numbered(id);
    if (repository.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    const size = String(repository.api().readWithin().pageOn('github'));
    const tail = `/deployments/${named}/statuses?per_page=${size}`;
    return new Listing(repository.api(), repository.url() + tail, statuses);
}
