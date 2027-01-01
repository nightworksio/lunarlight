// A check of a commit come to stand elsewhere, a check run or a commit status, and a check suite,
// as a webhook delivers each.

import {
    Check,
    CheckSuite,
    type Forge,
    type Moment,
    type RepositoryInfo,
} from '@nightworksio/lunarlight-forge';
import {
    items,
    maybe,
    maybeText,
    members,
    needed,
    text,
} from '@nightworksio/lunarlight-forge/family/read';
import type { Node } from '@nightworksio/lunarlight-json';

import { type Told, HappenedIn, hubRepository, hubTold, latest, sender } from './delivered.ts';

/**
 * The most branches GitHub names in a `status` event: "The array includes a maximum of 10
 * branches", as its documentation of the event says
 * (<https://docs.github.com/en/webhooks/webhook-events-and-payloads#status>).
 */
export const GITHUB_MOST_STATUS_BRANCHES = 10;

/** The event GitHub names a check run's by. */
export const CHECK_RUN = 'check_run';

/**
 * A check's event: GitHub's `check_run`, and GitHub's and Gitea's `status`, which the check's
 * {@link Check.kind} tells apart.
 */
export class CheckEvent extends HappenedIn {
    readonly #check: Check;
    readonly #sha: string;
    readonly #changed: Moment | undefined;
    readonly #branches: readonly string[] | undefined;

    private constructor(
        source: RepositoryInfo,
        told: Told,
        check: Check,
        [sha, changed, branches]: readonly [
            string,
            Moment | undefined,
            readonly string[] | undefined,
        ],
    ) {
        super(source, told);
        this.#check = check;
        this.#sha = sha;
        this.#changed = changed;
        this.#branches = branches;
    }

    /**
     * The check event `forge` sent as `node`, named `name`.
     *
     * @internal
     */
    static read(forge: Forge, name: string, node: Node): CheckEvent {
        const found = members(node);
        const source = hubRepository(forge, found);
        if (name === CHECK_RUN) {
            const written = needed(found, CHECK_RUN);
            const ran = members(written);
            return new CheckEvent(source, hubTold(forge, found), Check.run(written), [
                text(ran, 'head_sha'),
                latest(maybeText(ran, 'completed_at'), maybeText(ran, 'started_at')),
                undefined,
            ]);
        }
        const branches = maybe(found, 'branches');
        const named =
            branches === undefined
                ? undefined
                : items(branches).map((branch) => text(members(branch), 'name'));
        return new CheckEvent(
            source,
            { said: '', actor: sender(forge, found) },
            Check.status(forge, node),
            [
                text(found, 'sha'),
                latest(maybeText(found, 'updated_at'), maybeText(found, 'created_at')),
                named,
            ],
        );
    }

    /** The check, as it is after the event. */
    check(): Check {
        return this.#check;
    }

    /** The commit it checks. */
    sha(): string {
        return this.#sha;
    }

    /**
     * When it came to stand so, where the forge says: when a check run ended, or before that began,
     * and when a status was set.
     */
    changed(): Moment | undefined {
        return this.#changed;
    }

    /**
     * The branches the commit is on, as GitHub's `status` event names them: none of them where it
     * is on no branch, and nothing where the forge did not say, as no check run's event does. The
     * commit may be behind the head of each.
     */
    branches(): readonly string[] | undefined {
        return this.#branches;
    }

    /**
     * Whether the commit may be on more branches than {@link CheckEvent.branches} names, as GitHub
     * names at most {@link GITHUB_MOST_STATUS_BRANCHES} and says nothing of the rest: a caller that
     * looks for one branch and does not find it does not know.
     */
    branchesCutShort(): boolean {
        return (this.#branches?.length ?? 0) >= GITHUB_MOST_STATUS_BRANCHES;
    }
}

/** A check suite's event, GitHub's `check_suite`. */
export class CheckSuiteEvent extends HappenedIn {
    readonly #suite: CheckSuite;

    private constructor(source: RepositoryInfo, told: Told, suite: CheckSuite) {
        super(source, told);
        this.#suite = suite;
    }

    /**
     * The check suite event GitHub sent as `node`.
     *
     * @internal
     */
    static read(forge: Forge, node: Node): CheckSuiteEvent {
        const found = members(node);
        const suite = CheckSuite.read(needed(found, 'check_suite'));
        return new CheckSuiteEvent(hubRepository(forge, found), hubTold(forge, found), suite);
    }

    /** The check suite, as it is after the event. */
    suite(): CheckSuite {
        return this.#suite;
    }
}
