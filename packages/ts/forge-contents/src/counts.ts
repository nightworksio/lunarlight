// How many issues are open, closed and in all, of a GitLab project or group, in a milestone.

import { ForgeError, Get, Owner, type Repository } from '@nightworksio/lunarlight-forge';
import { get, queried } from '@nightworksio/lunarlight-forge/family/ask';
import { members, needed, number, root } from '@nightworksio/lunarlight-forge/family/read';

import { groupUrl } from './group.ts';

/** How many issues a milestone holds, as GitLab counts them. */
export class IssueCounts {
    readonly #open: number;
    readonly #closed: number;
    readonly #all: number;

    /** @internal */
    constructor(open: number, closed: number, all: number) {
        this.#open = open;
        this.#closed = closed;
        this.#all = all;
    }

    /** How many are open. */
    open(): number {
        return this.#open;
    }

    /** How many are closed. */
    closed(): number {
        return this.#closed;
    }

    /** How many there are in all, as GitLab counts them: it counts them apart, and says it. */
    all(): number {
        return this.#all;
    }
}

/** The counts GitLab answered, as its statistics of issues write them. */
function counted(_forge: unknown, body: string): IssueCounts {
    const statistics = members(needed(members(root(body)), 'statistics'));
    const counts = members(needed(statistics, 'counts'));
    return new IssueCounts(
        number(counts, 'opened'),
        number(counts, 'closed'),
        number(counts, 'all'),
    );
}

/**
 * The tail of the query of the counts of the issues in the milestone titled `title`.
 *
 * @throws {ForgeError} `bad_name` where `title` is empty or longer than is read
 */
function statistics(title: string): string {
    return `/issues_statistics?milestone=${queried(title)}`;
}

/**
 * The flow that counts the issues in the milestone titled `title`, which GitLab names a milestone
 * by in a query: of a GitLab project, or of every project of a GitLab group. It finds nothing
 * where there is no such project or group, or none the token is shown. GitHub and Forgejo count a
 * milestone's issues in the milestone itself, as `Milestone.openIssues` reads them.
 *
 * @throws {ForgeError} `unsupported` on GitHub and Forgejo, and for an owner that is no GitLab
 *   group; `bad_name` where `title` is empty or longer than is read
 */
export function issueCounts(of: Repository | Owner, title: string): Get<IssueCounts> {
    if (of instanceof Owner) {
        const url = groupUrl(of, statistics(title));
        return new Get('gitlab', of.api().request('GET', url), counted);
    }
    if (of.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    return new Get(of.forge(), get(of, statistics(title)), counted);
}
