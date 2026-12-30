// A pull request's review, as each forge describes one, read into one review state.

import { upper } from '@nightworksio/lunarlight-shared';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account } from './account.ts';
import type { Forge } from './forge.ts';
import type { Moment } from './moment.ts';
import { atAny, flag, maybe, maybeFlag, maybeText, members, number, text } from './read.ts';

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

/** The state each forge's word names, in capitals: GitHub's webhook writes it in lower case. */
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

/** What a review holds. */
interface ReviewFields {
    readonly id: number | undefined;
    readonly author: Account | undefined;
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
            author: Account.maybe(forge, maybe(found, 'user')),
            said: text(found, 'state'),
            commit: maybeText(found, 'commit_id'),
            association: maybeText(found, 'author_association'),
            official: maybeFlag(found, 'official'),
            dismissed: flag(found, 'dismissed'),
            submitted: maybeText(found, 'submitted_at'),
        };
        const state = STATES.get(upper(read.said)) ?? 'other';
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
    static approval(author: Account | undefined): Review {
        return Review.sent(author, 'approved', LAB_APPROVED);
    }

    /**
     * The review `author` sent that stands as `state`, which the forge names `said`, and of which
     * it says no more, as Forgejo's webhook does not.
     *
     * @internal
     */
    static sent(author: Account | undefined, state: ReviewState, said: string): Review {
        return new Review({
            id: undefined,
            author,
            state,
            said,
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
    author(): Account | undefined {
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
