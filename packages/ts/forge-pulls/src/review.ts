// A pull request's reviews, each read into one review state, and an approval given at the head the
// caller saw.

import {
    Create,
    type Forge,
    ForgeError,
    Listing,
    type Moment,
    type Repository,
} from '@nightworksio/lunarlight-forge';
import { fullSha, numbered, send } from '@nightworksio/lunarlight-forge/family/ask';
import { type End, pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    atAny,
    flag,
    items,
    listed,
    maybe,
    maybeFlag,
    maybeText,
    members,
    number,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

import { Identified } from './account.ts';
import type { Node } from './node.ts';

/**
 * Where a review stands, read into one whichever forge said it: `approved` (GitHub's and Forgejo's
 * `APPROVED`, and every approval GitLab lists); `changes_requested` (GitHub's `CHANGES_REQUESTED`,
 * Forgejo's `REQUEST_CHANGES`); `commented` (GitHub's `COMMENTED`, Forgejo's `COMMENT`);
 * `dismissed`; `pending`, not yet submitted; and `other`, a state this does not read, kept as the
 * forge said it.
 */
export type ReviewState =
    'approved' | 'changes_requested' | 'commented' | 'dismissed' | 'pending' | 'other';

/** Every review state, in the order Rust lists them. */
export const REVIEW_STATES: readonly ReviewState[] = [
    'approved',
    'changes_requested',
    'commented',
    'dismissed',
    'pending',
    'other',
];

/** The state each forge's word names. */
const STATES: ReadonlyMap<string, ReviewState> = new Map([
    ['APPROVED', 'approved'],
    ['CHANGES_REQUESTED', 'changes_requested'],
    ['REQUEST_CHANGES', 'changes_requested'],
    ['COMMENTED', 'commented'],
    ['COMMENT', 'commented'],
    ['DISMISSED', 'dismissed'],
    ['PENDING', 'pending'],
]);

/** What GitLab's approval is said as, which names no state of its own. */
const LAB_APPROVED = 'approved';

/** The event GitHub and Forgejo approve a pull request by. */
const APPROVE = 'APPROVE';

/** What a review holds. */
interface ReviewFields {
    readonly id: number | undefined;
    readonly author: Identified | undefined;
    readonly state: ReviewState;
    readonly said: string;
    readonly commit: string | undefined;
    readonly association: string | undefined;
    readonly official: boolean | undefined;
    readonly dismissed: boolean;
    readonly submitted: Moment | undefined;
}

/** A review of a pull request, or one of GitLab's approvals of a merge request. */
export class Review {
    readonly #of: ReviewFields;

    private constructor(fields: ReviewFields) {
        this.#of = fields;
    }

    /**
     * The review `node` describes, as GitHub and Forgejo write one.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): Review {
        const found = members(node);
        const read = {
            id: number(found, 'id'),
            author: Identified.maybe(forge, maybe(found, 'user')),
            said: text(found, 'state'),
            commit: maybeText(found, 'commit_id'),
            association: maybeText(found, 'author_association'),
            official: maybeFlag(found, 'official'),
            dismissed: flag(found, 'dismissed'),
            submitted: maybeText(found, 'submitted_at'),
        };
        const state = STATES.get(read.said) ?? 'other';
        return new Review({
            ...read,
            state,
            commit: read.commit === '' ? undefined : read.commit,
            dismissed: read.dismissed || state === 'dismissed',
            submitted: atAny(read.submitted),
        });
    }

    /**
     * GitLab's approval by `author`, which names no number, commit or time of its own.
     *
     * @internal
     */
    static approval(author: Identified | undefined): Review {
        return new Review({
            id: undefined,
            author,
            state: 'approved',
            said: LAB_APPROVED,
            commit: undefined,
            association: undefined,
            official: undefined,
            dismissed: false,
            submitted: undefined,
        });
    }

    /** The forge's id of it: GitHub's and Forgejo's; GitLab's approvals have none. */
    id(): number | undefined {
        return this.#of.id;
    }

    /** Who reviewed, where the forge names them. */
    author(): Identified | undefined {
        return this.#of.author;
    }

    /** Where it stands. */
    state(): ReviewState {
        return this.#of.state;
    }

    /**
     * The forge's own word for where it stands, such as `APPROVED`; GitLab lists approvals alone,
     * each `approved` here.
     */
    said(): string {
        return this.#of.said;
    }

    /**
     * The commit it reviewed: the head the pull request had then. GitLab names none, so an approval
     * it lists proves nothing of the head.
     */
    commit(): string | undefined {
        return this.#of.commit;
    }

    /** How its author is tied to the repository, in GitHub's own word, such as `MEMBER`. */
    association(): string | undefined {
        return this.#of.association;
    }

    /** Whether Forgejo counts it toward the approvals its branch protection requires. */
    official(): boolean | undefined {
        return this.#of.official;
    }

    /** Whether it was dismissed: GitHub's state `DISMISSED`, and Forgejo's flag beside a state. */
    dismissed(): boolean {
        return this.#of.dismissed;
    }

    /** When it was sent, where the forge says: a pending one is not yet. */
    submitted(): Moment | undefined {
        return this.#of.submitted;
    }
}

/** The approvers GitLab's approvals `found` list, each where it names its user. */
function approvers(found: Members): readonly (Identified | undefined)[] {
    return listed(found, 'approved_by').map((approver) =>
        Identified.maybe('gitlab', maybe(members(approver), 'user')),
    );
}

/**
 * The reviews one page of `forge`'s lists, how many it lists, and where the listing stands after
 * it: GitLab lists its approvals in one answer, which is the last.
 */
function page(forge: Forge, body: string): readonly [readonly Review[], number, End] {
    if (forge === 'gitlab') {
        const reviews = approvers(members(root(body))).map((author) => Review.approval(author));
        return [reviews, reviews.length, 'last'];
    }
    const reviews = items(root(body)).map((node) => Review.read(forge, node));
    return [reviews, reviews.length, 'paged'];
}

/** What an approval came to: who approves the pull request, the approval given among them. */
export class Approval {
    readonly #approvedBy: readonly Identified[];

    /** @internal */
    constructor(approvedBy: readonly Identified[]) {
        this.#approvedBy = approvedBy;
    }

    /**
     * Who approved: on GitHub and Forgejo the account of the token the review was sent with, and on
     * GitLab everyone who has approved the merge request, this approval among them.
     */
    approvedBy(): readonly Identified[] {
        return this.#approvedBy;
    }
}

/** The approval `forge` answered with. */
function approval(forge: Forge, body: string): Approval {
    if (forge === 'gitlab') {
        const named = approvers(members(root(body)));
        return new Approval(named.filter((author) => author !== undefined));
    }
    const author = Review.read(forge, root(body)).author();
    return new Approval(author === undefined ? [] : [author]);
}

/**
 * The flow that lists the reviews of `repository`'s pull request `number`, the oldest first:
 * GitHub's and Forgejo's reviews, and GitLab's approvals, each `approved` with no commit, as GitLab
 * says no more of them. Nothing where there is no such pull request.
 *
 * @throws {ForgeError} `bad_name` where `number` is no whole number of none or more up to
 *   `MOST_NUMBER`
 */
export function reviews(repository: Repository, number: number): Listing<Review> {
    const named = numbered(number);
    const size = String(pageSize(repository.api()));
    const tail = {
        github: `/pulls/${named}/reviews?per_page=${size}`,
        gitlab: `/merge_requests/${named}/approvals`,
        forgejo: `/pulls/${named}/reviews?limit=${size}`,
    }[repository.forge()];
    return new Listing(repository.api(), repository.url() + tail, page);
}

/**
 * The flow that approves `repository`'s pull request `number` at `head`, the head the caller saw:
 * GitHub's and Forgejo's review that approves at that commit, and GitLab's approval, which GitLab
 * refuses where the head has moved on.
 *
 * @throws {ForgeError} `bad_name` where `number` is no whole number of none or more up to
 *   `MOST_NUMBER`, or `head` is no commit's full id
 */
export function approve(repository: Repository, number: number, head: string): Create<Approval> {
    const named = numbered(number);
    if (!fullSha(head)) {
        throw new ForgeError('bad_name');
    }
    const request =
        repository.forge() === 'gitlab'
            ? send(repository, `/merge_requests/${named}/approve`, { sha: head })
            : send(repository, `/pulls/${named}/reviews`, { event: APPROVE, commit_id: head });
    return new Create(repository.forge(), request, approval);
}
