// A pull request opened, changed, closed or merged, as a webhook delivers it.

import {
    Account,
    type Forge,
    PullRequest,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import {
    type Members,
    flag,
    items,
    malformed,
    maybe,
    maybeFlag,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    text,
    wholeIn,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { hookAt, hookAtAny, hubRepository, labProject, sender, wrote } from './delivered.ts';
import { LAB_APPROVED, ReviewEvent } from './review-event.ts';

/**
 * What a pull request event did, as every forge's actions are read into one: opened it (`opened`:
 * `opened`, GitLab's `open`), reopened it (`reopened`: `reopened`, GitLab's `reopen`), pushed
 * commits to the branch it brings (`pushed`: GitHub's `synchronize`, Forgejo's and Gitea's
 * `synchronized`, GitLab's `update` that names the head it had before), closed it without merging
 * it (`closed`: `closed` of one not merged, GitLab's `close`), merged it (`merged`: `closed` of one
 * merged, GitLab's `merge`), said a draft is ready to review (`ready`: GitHub's `ready_for_review`,
 * GitLab's `update` whose changes make it no draft) or made it a draft again (`drafted`: GitHub's
 * `converted_to_draft`, GitLab's `update` whose changes make it one), or anything else (`other`).
 * Forgejo and Gitea tell a draft by its title, and send an edit of it.
 */
export type PullAction =
    'opened' | 'reopened' | 'pushed' | 'closed' | 'merged' | 'ready' | 'drafted' | 'other';

/** Every pull request action, in the order Rust lists them. */
export const PULL_ACTIONS: readonly PullAction[] = [
    'opened',
    'reopened',
    'pushed',
    'closed',
    'merged',
    'ready',
    'drafted',
    'other',
];

/** The action GitHub, Forgejo or Gitea name `said`, of `pull` as it is after it. */
function hubAction(forge: Forge, said: string, pull: PullRequest): PullAction {
    switch (said) {
        case 'opened':
        case 'reopened':
            return said;
        case 'closed':
            return pull.state() === 'merged' ? 'merged' : 'closed';
        case 'synchronized':
            return forge === 'forgejo' ? 'pushed' : 'other';
        case 'synchronize':
            return forge === 'github' ? 'pushed' : 'other';
        case 'ready_for_review':
            return forge === 'github' ? 'ready' : 'other';
        case 'converted_to_draft':
            return forge === 'github' ? 'drafted' : 'other';
        default:
            return 'other';
    }
}

/**
 * The action GitLab names `said`, an update naming the head it had before where `pushed`, and what
 * it became where it changed whether it is a `draft`.
 */
function labAction(said: string, pushed: boolean, draft: boolean | undefined): PullAction {
    switch (said) {
        case 'open':
            return 'opened';
        case 'reopen':
            return 'reopened';
        case 'update':
            if (pushed) {
                return 'pushed';
            }
            if (draft === undefined) {
                return 'other';
            }
            return draft ? 'drafted' : 'ready';
        case 'close':
            return 'closed';
        case 'merge':
            return 'merged';
        default:
            return 'other';
    }
}

/** Where a GitLab merge request whose `state` is `said` stands. */
function labState(said: string): 'open' | 'closed' | 'merged' {
    switch (said) {
        // Locked is the moment it is merged: it is open until it is.
        case 'opened':
        case 'locked':
            return 'open';
        case 'merged':
        case 'closed':
            return said;
        default:
            throw malformed();
    }
}

/** What an event says beside its pull request's fields, each nothing where its forge does not. */
interface Beside {
    readonly actor: Account | undefined;
    readonly reason: string | undefined;
    readonly before: string | undefined;
    readonly reviewers: readonly Account[] | undefined;
    readonly requestedTeams: readonly string[] | undefined;
    readonly mergeState: string | undefined;
}

/** What each item of the list `found` names `name` is, by `read`, where the list is there. */
function listedIn<T>(
    found: Members,
    name: string,
    read: (node: Node) => T,
): readonly T[] | undefined {
    const listed = maybe(found, name);
    return listed === undefined ? undefined : items(listed).map(read);
}

/**
 * The reviewers the merge request event `found` names, or nothing where GitLab did not say: it
 * leaves `reviewers` out where there are none, and says so by the `reviewer_ids` of `attributes`,
 * which an older one does not send.
 */
function labReviewers(found: Members, attributes: Members): readonly Account[] | undefined {
    const ids = listedIn(attributes, 'reviewer_ids', wholeIn);
    const named = listedIn(found, 'reviewers', (node) => Account.read('gitlab', node));
    return named ?? (ids?.length === 0 ? [] : undefined);
}

/** A pull request event, as any of the forges describes it. */
export class PullEvent {
    readonly #source: RepositoryInfo;
    readonly #action: PullAction;
    readonly #said: string;
    readonly #pull: PullRequest;
    readonly #beside: Beside;

    private constructor(
        source: RepositoryInfo,
        [action, said]: readonly [PullAction, string],
        pull: PullRequest,
        beside: Beside,
    ) {
        this.#source = source;
        this.#action = action;
        this.#said = said;
        this.#pull = pull;
        this.#beside = beside;
    }

    /**
     * The pull request event `forge` sent as `node`, or the review a GitLab merge request's
     * `approved` is.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): PullEvent | ReviewEvent {
        if (forge === 'gitlab') {
            return PullEvent.#lab(node);
        }
        const found = members(node);
        const said = text(found, 'action');
        const written = needed(found, 'pull_request');
        const pull = PullRequest.read(forge, written);
        const of = members(written);
        return new PullEvent(
            hubRepository(forge, found),
            [hubAction(forge, said, pull), said],
            pull,
            {
                actor: sender(forge, found),
                reason: maybeText(found, 'reason'),
                before: maybeText(found, 'before'),
                reviewers: listedIn(of, 'requested_reviewers', (node) => Account.read(forge, node)),
                requestedTeams: listedIn(of, 'requested_teams', (team) =>
                    text(members(team), 'slug'),
                ),
                mergeState: maybeText(of, 'mergeable_state'),
            },
        );
    }

    /**
     * The merge request event GitLab sent as `node`, or the review GitLab tells as one of its
     * actions: `approved`, a review sent that approves it, by who acted.
     */
    static #lab(node: Node): PullEvent | ReviewEvent {
        const found = members(node);
        const user = maybe(found, 'user');
        const source = labProject(found);
        const attributes = members(needed(found, 'object_attributes'));
        const last = maybe(attributes, 'last_commit');
        const read = {
            number: number(attributes, 'iid'),
            title: text(attributes, 'title'),
            body: maybeText(attributes, 'description'),
            url: text(attributes, 'url'),
            state: text(attributes, 'state'),
            said: maybeText(attributes, 'action') ?? '',
            draft: flag(attributes, 'draft'),
            wip: flag(attributes, 'work_in_progress'),
            head: maybeText(attributes, 'source_branch'),
            base: maybeText(attributes, 'target_branch'),
            sha: last === undefined ? undefined : text(members(last), 'id'),
            oldrev: maybeText(attributes, 'oldrev'),
            created: text(attributes, 'created_at'),
            updated: maybeText(attributes, 'updated_at'),
            author: maybeNumber(attributes, 'author_id'),
        };
        const mergeState = maybeText(attributes, 'detailed_merge_status');
        const reviewers = labReviewers(found, attributes);
        const labelled = maybe(found, 'labels');
        const labels = (labelled === undefined ? [] : items(labelled)).map((label) =>
            text(members(label), 'title'),
        );
        const acted = Account.maybe('gitlab', user);
        const changes = maybe(found, 'changes');
        const changed = changes === undefined ? undefined : maybe(members(changes), 'draft');
        const became = changed === undefined ? undefined : maybeFlag(members(changed), 'current');
        const action = labAction(read.said, read.oldrev !== undefined, became);
        const authored = action === 'opened' || wrote(acted, read.author);
        const pull = PullRequest.of({
            number: read.number,
            title: read.title,
            body: read.body,
            state: labState(read.state),
            // `work_in_progress` is the name GitLab gave it before `draft`.
            draft: read.draft || read.wip,
            author: authored ? acted : undefined,
            base: read.base,
            head: read.head,
            headSha: read.sha,
            mergedBy: action === 'merged' ? acted : undefined,
            labels,
            url: read.url,
            created: hookAt(read.created),
            updated: hookAtAny(read.updated),
            merged: undefined,
            closed: undefined,
        });
        if (read.said === LAB_APPROVED) {
            return ReviewEvent.labApproved(source, acted, pull);
        }
        return new PullEvent(source, [action, read.said], pull, {
            actor: acted,
            reason: undefined,
            before: read.oldrev,
            reviewers,
            requestedTeams: undefined,
            mergeState,
        });
    }

    /** The full path of the repository it is to be merged into. */
    repository(): string {
        return this.#source.path;
    }

    /**
     * The repository it is to be merged into, as the delivery describes it: its id, its page, who may see it and
     * the rest a caller routes or filters by, each where the forge says.
     */
    source(): RepositoryInfo {
        return this.#source;
    }

    /** What it did to the pull request. */
    action(): PullAction {
        return this.#action;
    }

    /** The forge's own word for what it did, which {@link PullEvent.action} reads; empty where GitLab names none. */
    said(): string {
        return this.#said;
    }

    /**
     * Who did it, where the forge names them: GitHub's and Forgejo's `sender`, and GitLab's `user`.
     * An approval GitLab tells by its `approval` is that account's, and so is one taken back by its
     * `unapproval`, but for one GitLab took back itself, as it may where commits are pushed: that
     * is no act of whoever it names.
     */
    actor(): Account | undefined {
        return this.#beside.actor;
    }

    /**
     * Why GitHub took it out of its merge queue, in GitHub's own word, where the event is that: its
     * `reason` of `dequeued`. Its documentation lists none of the words.
     */
    reason(): string | undefined {
        return this.#beside.reason;
    }

    /**
     * Who is asked to review it: GitHub's and Forgejo's requested reviewers, who have not yet, and
     * GitLab's reviewers, who may have. None of them where nobody is asked, and nothing where the
     * forge did not say: a caller that acts where nobody is asked is not to take the one for the
     * other.
     */
    reviewers(): readonly Account[] | undefined {
        return this.#beside.reviewers;
    }

    /**
     * The teams asked to review it, each by its slug, on GitHub: none of them where no team is
     * asked, and nothing where the forge did not say. GitLab asks no group so, and Forgejo's teams
     * have no slug.
     */
    requestedTeams(): readonly string[] | undefined {
        return this.#beside.requestedTeams;
    }

    /**
     * Where its merge stands, in the forge's own word: GitHub's `mergeable_state`, such as `clean`,
     * and GitLab's `detailed_merge_status`, such as `mergeable` or `ci_must_pass`.
     */
    mergeState(): string | undefined {
        return this.#beside.mergeState;
    }

    /**
     * The commit the branch it brings was at before commits were pushed to it, where the forge
     * says: GitHub's `before` and GitLab's `oldrev`. Where it is at after is the pull request's
     * {@link PullRequest.headSha}.
     */
    before(): string | undefined {
        return this.#beside.before;
    }

    /**
     * The pull request, as it is after the event. GitLab's hook names the account that acted
     * alone, so its author is named only where the event opened it, and who merged it only where
     * the event merged it.
     */
    pull(): PullRequest {
        return this.#pull;
    }
}
