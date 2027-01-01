// What a pull request's read says beside its title, its state and its branches: its id in GitHub's
// GraphQL API, the repositories its branches are in, who is asked to review it, whether and how it
// can merge, and the pipeline of its head, each where its forge says it. A merge queue weighs these
// before it hands a pull request on, and a forge that says nothing of one leaves it none.

import { lower } from '@nightworksio/lunarlight-shared';
import { Account, type Forge, PullRequest, type Visibility } from '@nightworksio/lunarlight-forge';
import {
    type Members,
    hubRead,
    items,
    maybe,
    maybeFlag,
    maybeNumber,
    maybeText,
    members,
    number,
    root,
    text,
    visibilityFlagged,
    visibilityNamed,
} from '@nightworksio/lunarlight-forge/family/read';

import type { Node } from './node.ts';

/** GitLab's state of a merge request that is being merged. */
const LOCKED = 'locked';

/** The pipeline GitLab ran on a merge request's head, as its read names it. */
export class HeadPipeline {
    readonly #id: number;
    readonly #sha: string;
    readonly #status: string;

    private constructor(id: number, sha: string, status: string) {
        this.#id = id;
        this.#sha = sha;
        this.#status = status;
    }

    /**
     * The pipeline `node` describes, as GitLab names a merge request's head pipeline.
     *
     * @internal
     */
    static read(node: Node): HeadPipeline {
        const found = members(node);
        return new HeadPipeline(number(found, 'id'), text(found, 'sha'), text(found, 'status'));
    }

    /** GitLab's number of the pipeline. */
    id(): number {
        return this.#id;
    }

    /**
     * The commit it ran on: the head it proves, which may be older than the merge request's head
     * where a push came after it.
     */
    sha(): string {
        return this.#sha;
    }

    /** Where it stands, in GitLab's own word, such as `running` or `success`. */
    status(): string {
        return this.#status;
    }
}

/** What a pull request's read says beside its fields, each none where its forge does not say it. */
interface DetailFields {
    readonly author: Account | undefined;
    readonly mergedBy: Account | undefined;
    readonly nodeId: string | undefined;
    readonly headRepository: string | undefined;
    readonly sourceProject: number | undefined;
    readonly targetProject: number | undefined;
    readonly fork: boolean | undefined;
    readonly reviewers: readonly Account[] | undefined;
    readonly requestedTeams: readonly string[] | undefined;
    readonly milestone: string | undefined;
    readonly association: string | undefined;
    readonly mergeable: boolean | undefined;
    readonly mergeState: string | undefined;
    readonly conflicts: boolean | undefined;
    readonly autoMerge: boolean | undefined;
    readonly headPipeline: HeadPipeline | undefined;
    readonly diverged: number | undefined;
    readonly mergeBase: string | undefined;
    readonly repositoryId: number | undefined;
    readonly baseVisibility: Visibility | undefined;
    readonly locked: boolean;
}

/**
 * A pull request, as the core's `PullRequest` reads one, with what its read says beside: what a
 * caller decides a merge by.
 */
export class Detailed {
    readonly #pull: PullRequest;
    readonly #of: DetailFields;

    private constructor(pull: PullRequest, fields: DetailFields) {
        this.#pull = pull;
        this.#of = fields;
    }

    /**
     * The pull request `node` describes, as `forge` writes one, read in detail.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Detailed {
        const pull = PullRequest.read(forge, node);
        const found = members(node);
        return new Detailed(pull, forge === 'gitlab' ? lab(found) : hub(forge, found));
    }

    /**
     * Reads `node` as a pull request as `forge`, GitHub or Forgejo, writes one, each member as what
     * it is and nothing of what it says held to more: the shape the crate reads a search's item in
     * before it asks whether it is a pull request, so an item of another shape refuses the page
     * and one of this shape that is no pull request is passed over whatever it says.
     *
     * @internal
     */
    static shaped(forge: Forge, node: Node): void {
        const found = members(node);
        hubRead(forge, found);
        hub(forge, found);
    }

    /**
     * The pull request `forge` answered with, read in detail.
     *
     * @internal
     */
    static one(forge: Forge, body: string): Detailed {
        return Detailed.read(forge, root(body));
    }

    /** The pull request, as the core reads it. */
    pull(): PullRequest {
        return this.#pull;
    }

    /**
     * The same read of `pull` in place of the pull request, as a listing that says more of it than
     * its item does, such as Forgejo's search of a draft, reads it.
     *
     * @internal
     */
    with(pull: PullRequest): Detailed {
        return new Detailed(pull, this.#of);
    }

    /** Who opened it, with the forge's number of them, where the forge names them. */
    author(): Account | undefined {
        return this.#of.author;
    }

    /** Who merged it, with the forge's number of them, where the forge names them. */
    mergedBy(): Account | undefined {
        return this.#of.mergedBy;
    }

    /**
     * Its id in GitHub's GraphQL API, which a mutation names it by, such as the one that hands it
     * to the merge queue; GitLab and Forgejo name none.
     */
    nodeId(): string | undefined {
        return this.#of.nodeId;
    }

    /**
     * The full path of the repository its head branch is in, on GitHub and Forgejo: another owner's
     * fork where it is one, and none where that repository is gone.
     */
    headRepository(): string | undefined {
        return this.#of.headRepository;
    }

    /** GitLab's number of the project its source branch is in. */
    sourceProject(): number | undefined {
        return this.#of.sourceProject;
    }

    /** GitLab's number of the project it is to be merged into. */
    targetProject(): number | undefined {
        return this.#of.targetProject;
    }

    /**
     * Whether its head is in a repository other than its base, a fork: told by their paths on
     * GitHub and Forgejo, in any ASCII case, and by the projects' numbers on GitLab; none where the
     * forge names either not.
     */
    fork(): boolean | undefined {
        return this.#of.fork;
    }

    /**
     * Who is asked to review it: GitHub's and Forgejo's requested reviewers, who have not yet, and
     * GitLab's reviewers, who may have. None of them where nobody is asked, and nothing where the
     * forge did not say: a caller that acts where nobody is asked is not to take the one for the
     * other.
     */
    reviewers(): readonly Account[] | undefined {
        return this.#of.reviewers;
    }

    /**
     * The teams asked to review it, each by its slug, on GitHub: none of them where no team is
     * asked, and nothing where the forge did not say. GitLab asks no group so, and Forgejo's teams
     * have no slug.
     */
    requestedTeams(): readonly string[] | undefined {
        return this.#of.requestedTeams;
    }

    /** The title of the milestone it is in, where it is in one. */
    milestone(): string | undefined {
        return this.#of.milestone;
    }

    /**
     * How its author is tied to the repository, in GitHub's own word, such as `MEMBER` or
     * `FIRST_TIME_CONTRIBUTOR`.
     */
    association(): string | undefined {
        return this.#of.association;
    }

    /**
     * Whether GitHub or Forgejo can merge it as it stands: none while GitHub works it out, which a
     * listing never waits for, so a read of it alone says.
     */
    mergeable(): boolean | undefined {
        return this.#of.mergeable;
    }

    /**
     * Where its merge stands, in the forge's own word: GitHub's `mergeable_state`, such as `clean`,
     * `blocked` or `dirty`, and GitLab's `detailed_merge_status`, such as `mergeable` or
     * `ci_must_pass`.
     */
    mergeState(): string | undefined {
        return this.#of.mergeState;
    }

    /** Whether it conflicts with its base, as GitLab says it; GitHub tells it by `dirty`. */
    conflicts(): boolean | undefined {
        return this.#of.conflicts;
    }

    /**
     * Whether it is set to merge once its checks pass: GitHub's auto-merge, and GitLab's merge when
     * the pipeline succeeds.
     */
    autoMerge(): boolean | undefined {
        return this.#of.autoMerge;
    }

    /** The pipeline GitLab ran on its head, where it ran one. */
    headPipeline(): HeadPipeline | undefined {
        return this.#of.headPipeline;
    }

    /**
     * How many commits its base holds that its head lacks, as GitLab counts them where it is read
     * in detail by `pullDetailed`.
     */
    diverged(): number | undefined {
        return this.#of.diverged;
    }

    /** The commit Forgejo merges its head from: its base is up to date where that is its head. */
    mergeBase(): string | undefined {
        return this.#of.mergeBase;
    }

    /**
     * The forge's number of the repository it is to be merged into: GitHub's and Forgejo's base
     * repository's, GitLab's project's.
     */
    repositoryId(): number | undefined {
        return this.#of.repositoryId;
    }

    /** Who may see the repository it is to be merged into, on GitHub and Forgejo. */
    baseVisibility(): Visibility | undefined {
        return this.#of.baseVisibility;
    }

    /**
     * Whether GitLab is merging it: GitLab's state `locked`, which the core reads as `open` all the
     * same, as it is open until it is merged.
     */
    locked(): boolean {
        return this.#of.locked;
    }
}

/**
 * Who may see the repository `found` describes: as GitHub names it, or else as GitHub's older
 * servers and Forgejo flag it, each read as the core reads a repository's.
 */
function visibility(found: Members): Visibility | undefined {
    const said = maybeText(found, 'visibility');
    if (said !== undefined) {
        return visibilityNamed(said);
    }
    const flagged = maybeFlag(found, 'private');
    // Read whether or not the flags are asked, as the crate reads every member it names.
    const internal = maybeFlag(found, 'internal') === true;
    return flagged === undefined ? undefined : visibilityFlagged(flagged, internal);
}

/** The repository the branch `found` names `name` is in, where it names one. */
function repositoryOf(found: Members, name: string): Members | undefined {
    const branch = maybe(found, name);
    const repository = branch === undefined ? undefined : maybe(members(branch), 'repo');
    return repository === undefined ? undefined : members(repository);
}

/** The accounts the list `found` names `name` holds, or nothing where it is not there. */
function accounts(forge: Forge, found: Members, name: string): readonly Account[] | undefined {
    const listed = maybe(found, name);
    return listed === undefined
        ? undefined
        : items(listed).map((account) => Account.read(forge, account));
}

/** The slugs of the teams `found` says are asked to review it, or nothing where it does not say. */
function teams(found: Members): readonly string[] | undefined {
    const listed = maybe(found, 'requested_teams');
    return listed === undefined
        ? undefined
        : items(listed).map((team) => text(members(team), 'slug'));
}

/** The title of the milestone `found` names, where it names one. */
function milestone(found: Members): string | undefined {
    const named = maybe(found, 'milestone');
    return named === undefined ? undefined : text(members(named), 'title');
}

/**
 * Whether the member `name` is there, `null` or not: so that a forge that names it and says `null`
 * is told from one that does not name it.
 */
function present(found: Members, name: string): boolean | undefined {
    const member = found.get(name);
    return member === undefined ? undefined : member.kind !== 'null';
}

/** What a pull request as GitHub and Forgejo write one says beside its fields. */
function hub(forge: Forge, found: Members): DetailFields {
    const base = repositoryOf(found, 'base');
    const head = repositoryOf(found, 'head');
    const headRepository = head === undefined ? undefined : maybeText(head, 'full_name');
    const basePath = base === undefined ? undefined : maybeText(base, 'full_name');
    return {
        author: Account.maybe(forge, maybe(found, 'user')),
        mergedBy: Account.maybe(forge, maybe(found, 'merged_by')),
        nodeId: maybeText(found, 'node_id'),
        headRepository,
        sourceProject: undefined,
        targetProject: undefined,
        fork:
            headRepository === undefined || basePath === undefined
                ? undefined
                : lower(headRepository) !== lower(basePath),
        reviewers: accounts(forge, found, 'requested_reviewers'),
        requestedTeams: teams(found),
        milestone: milestone(found),
        association: maybeText(found, 'author_association'),
        mergeable: maybeFlag(found, 'mergeable'),
        mergeState: maybeText(found, 'mergeable_state'),
        conflicts: undefined,
        autoMerge: present(found, 'auto_merge'),
        headPipeline: undefined,
        diverged: undefined,
        mergeBase: maybeText(found, 'merge_base'),
        repositoryId: base === undefined ? undefined : maybeNumber(base, 'id'),
        baseVisibility: base === undefined ? undefined : visibility(base),
        locked: false,
    };
}

/**
 * What a merge request as GitLab writes one says beside its fields. `merge_user` is the name GitLab
 * gives who merged, `merged_by` the one it gave before and still sends.
 */
function lab(found: Members): DetailFields {
    const source = maybeNumber(found, 'source_project_id');
    const target = maybeNumber(found, 'target_project_id');
    const pipeline = maybe(found, 'head_pipeline');
    const mergedBy = Account.maybe('gitlab', maybe(found, 'merged_by'));
    return {
        author: Account.maybe('gitlab', maybe(found, 'author')),
        mergedBy: Account.maybe('gitlab', maybe(found, 'merge_user')) ?? mergedBy,
        nodeId: undefined,
        headRepository: undefined,
        sourceProject: source,
        targetProject: target,
        fork: source === undefined || target === undefined ? undefined : source !== target,
        reviewers: accounts('gitlab', found, 'reviewers'),
        requestedTeams: undefined,
        milestone: milestone(found),
        association: undefined,
        mergeable: undefined,
        mergeState: maybeText(found, 'detailed_merge_status'),
        conflicts: maybeFlag(found, 'has_conflicts'),
        autoMerge: maybeFlag(found, 'merge_when_pipeline_succeeds'),
        headPipeline: pipeline === undefined ? undefined : HeadPipeline.read(pipeline),
        diverged: maybeNumber(found, 'diverged_commits_count'),
        mergeBase: undefined,
        repositoryId: maybeNumber(found, 'project_id') ?? target,
        baseVisibility: undefined,
        locked: text(found, 'state') === LOCKED,
    };
}
