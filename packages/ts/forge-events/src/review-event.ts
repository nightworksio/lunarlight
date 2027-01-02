// A pull request reviewed, or a review of it edited or dismissed, as a webhook delivers it.

import {
    type Account,
    type Forge,
    PullRequest,
    Review,
    type ReviewState,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import { given, maybeText, members, needed } from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { type Told, HappenedIn, hubRepository, hubTold } from './delivered.ts';

/**
 * What a review event did, as each forge's actions are read into one: sent it (`submitted`:
 * GitHub's `submitted`, each of Forgejo's and Gitea's, and GitLab's merge request `approved`); edited what it says (`edited`, GitHub's);
 * dismissed it (`dismissed`, GitHub's); or anything else (`other`), which the event's
 * {@link ReviewEvent.said} names.
 */
export type ReviewAction = 'submitted' | 'edited' | 'dismissed' | 'other';

/** Every review action, in the order Rust lists them. */
export const REVIEW_ACTIONS: readonly ReviewAction[] = [
    'submitted',
    'edited',
    'dismissed',
    'other',
];

/** Forgejo's and Gitea's word for a review sent. */
const REVIEWED = 'reviewed';

/**
 * The action of GitLab's `Merge Request Hook` that tells a merge request approved, which is read as
 * a review sent that approves it.
 */
export const LAB_APPROVED = 'approved';

/** The events Forgejo and Gitea name a review by, each with where the review stands. */
export const REVIEWS: ReadonlyMap<string, ReviewState> = new Map<string, ReviewState>([
    ['pull_request_approved', 'approved'],
    ['pull_request_rejected', 'changes_requested'],
    ['pull_request_comment', 'commented'],
]);

/** The action GitHub, Forgejo or Gitea name `said`. */
function actionOf(forge: Forge, said: string): ReviewAction {
    if (forge === 'forgejo') {
        return said === REVIEWED ? 'submitted' : 'other';
    }
    return REVIEW_ACTIONS.find((action) => action === said) ?? 'other';
}

/** What a review's event holds of the review. */
interface ReviewedFields {
    readonly action: ReviewAction;
    readonly review: Review;
    readonly body: string | undefined;
    readonly url: string | undefined;
    readonly pull: PullRequest;
}

/**
 * A review's event: GitHub's `pull_request_review`, Forgejo's and Gitea's `pull_request_approved`,
 * `pull_request_rejected` and `pull_request_comment`, and GitLab's `Merge Request Hook` whose action
 * is `approved`, which GitLab tells as an event of the merge request.
 */
export class ReviewEvent extends HappenedIn {
    readonly #of: ReviewedFields;

    private constructor(source: RepositoryInfo, told: Told, fields: ReviewedFields) {
        super(source, told);
        this.#of = fields;
    }

    /**
     * The review event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): ReviewEvent {
        const found = members(node);
        const written = needed(found, 'review');
        const review = members(written);
        const told = hubTold(forge, found);
        const state = REVIEWS.get(name);
        const own = state === undefined;
        return new ReviewEvent(hubRepository(forge, found), told, {
            action: actionOf(forge, told.said),
            review: own ? Review.read(forge, written) : Review.sent(told.actor, state, name),
            body: given(maybeText(review, own ? 'body' : 'content')),
            url: own ? given(maybeText(review, 'html_url')) : undefined,
            pull: PullRequest.read(forge, needed(found, 'pull_request')),
        });
    }

    /**
     * The review GitLab's merge request `approved` is: one sent by who acted, that approves `pull`,
     * named as GitLab's approvals are listed.
     *
     * @internal
     */
    static labApproved(
        source: RepositoryInfo,
        actor: Account | undefined,
        pull: PullRequest,
    ): ReviewEvent {
        return new ReviewEvent(
            source,
            { said: LAB_APPROVED, actor },
            {
                action: 'submitted',
                review: Review.sent(actor, 'approved', LAB_APPROVED),
                body: undefined,
                url: undefined,
                pull,
            },
        );
    }

    /** What it did to the review. */
    action(): ReviewAction {
        return this.#of.action;
    }

    /**
     * The review, as it is after the event. Forgejo's, Gitea's and GitLab's hooks name no id of it,
     * nor the commit it reviewed, and its author is who sent it.
     */
    review(): Review {
        return this.#of.review;
    }

    /** What it says, where it says anything: GitLab's approval says nothing. */
    body(): string | undefined {
        return this.#of.body;
    }

    /** Its web page, on GitHub. */
    url(): string | undefined {
        return this.#of.url;
    }

    /** The pull request it reviews. */
    pull(): PullRequest {
        return this.#of.pull;
    }
}
