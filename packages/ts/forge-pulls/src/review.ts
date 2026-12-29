// A pull request's reviews, each read into one review state, and an approval given at the head the
// caller saw.

import {
    Account,
    Create,
    type Forge,
    ForgeError,
    Listing,
    type Repository,
    Review,
} from '@nightworksio/lunarlight-forge';
import { fullSha, numbered, send } from '@nightworksio/lunarlight-forge/family/ask';
import { type End, pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    type Members,
    items,
    listed,
    maybe,
    members,
    root,
} from '@nightworksio/lunarlight-forge/family/read';

/** The event GitHub and Forgejo approve a pull request by. */
const APPROVE = 'APPROVE';

/** The approvers GitLab's approvals `found` list, each where it names its user. */
function approvers(found: Members): readonly (Account | undefined)[] {
    return listed(found, 'approved_by').map((approver) =>
        Account.maybe('gitlab', maybe(members(approver), 'user')),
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
    readonly #approvedBy: readonly Account[];

    /** @internal */
    constructor(approvedBy: readonly Account[]) {
        this.#approvedBy = approvedBy;
    }

    /**
     * Who approved: on GitHub and Forgejo the account of the token the review was sent with, and on
     * GitLab everyone who has approved the merge request, this approval among them.
     */
    approvedBy(): readonly Account[] {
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
