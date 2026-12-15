// What waits in a branch's merge queue: GitHub's merge queue's entries, which its GraphQL API alone
// lists, a page at a time by the cursor each ends at, and the merge requests on GitLab's merge
// train, which its REST API lists. Forgejo has no queue.

import { type HttpResponse, Stamped } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { Account, type Page, type Weighed } from './account.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';
import { type Connection, connectionIn, found, graphedOf } from './graphql.ts';
import { type Graphed, Listing } from './listing.ts';
import type { Moment } from './moment.ts';
import { segment } from './names.ts';
import {
    at,
    items,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needed,
    number,
    root,
    text,
} from './read.ts';
import type { Repository } from './repository.ts';

/**
 * Where an entry of a merge queue stands, read into one whichever forge said it: `queued`, waiting
 * its turn (GitHub's `QUEUED`, GitLab's `idle`, and `stale`, whose pipeline is to run again);
 * `checking`, its checks running on what it would merge as (GitHub's `AWAITING_CHECKS`, GitLab's
 * `fresh`); `mergeable`, its checks passed, waiting for those ahead of it (GitHub's `MERGEABLE`);
 * `unmergeable`, leaving the queue as it cannot be merged (GitHub's `UNMERGEABLE`); `merging`
 * (GitHub's `LOCKED`, GitLab's `merging`); `merged` (GitLab's `merged` and `skip_merged`); and
 * `other`, a state this does not read, kept as the forge said it.
 */
export type QueueState =
    'queued' | 'checking' | 'mergeable' | 'unmergeable' | 'merging' | 'merged' | 'other';

/** Every state, in the order Rust lists them. */
export const QUEUE_STATES: readonly QueueState[] = [
    'queued',
    'checking',
    'mergeable',
    'unmergeable',
    'merging',
    'merged',
    'other',
];

/** The state each forge's word names. */
const STATES: Readonly<Record<'github' | 'gitlab', ReadonlyMap<string, QueueState>>> = {
    github: new Map([
        ['QUEUED', 'queued'],
        ['AWAITING_CHECKS', 'checking'],
        ['MERGEABLE', 'mergeable'],
        ['UNMERGEABLE', 'unmergeable'],
        ['LOCKED', 'merging'],
    ]),
    gitlab: new Map([
        ['idle', 'queued'],
        ['stale', 'queued'],
        ['fresh', 'checking'],
        ['merging', 'merging'],
        ['merged', 'merged'],
        ['skip_merged', 'merged'],
    ]),
};

/** The state `forge` names `said`, as it writes it. */
function stateOf(forge: 'github' | 'gitlab', said: string): QueueState {
    return STATES[forge].get(said) ?? 'other';
}

/** What an entry holds. */
interface EntryFields {
    readonly number: number;
    readonly state: QueueState;
    readonly said: string;
    readonly position: number | undefined;
    readonly queued: Moment;
    readonly estimate: number | undefined;
    readonly by: Account | undefined;
    readonly head: string | undefined;
    readonly url: string | undefined;
    readonly branch: string | undefined;
}

/** A pull request waiting in a branch's merge queue, as its forge lists it. */
export class QueueEntry {
    readonly #of: EntryFields;

    private constructor(fields: EntryFields) {
        this.#of = fields;
    }

    /** @internal */
    static of(fields: EntryFields): QueueEntry {
        return new QueueEntry(fields);
    }

    /**
     * The merge request on GitLab's merge train `node` describes, as its REST API writes one.
     *
     * @internal
     */
    static car(node: Node): QueueEntry {
        return car(node);
    }

    /** The number of its pull request, or of GitLab's merge request. */
    number(): number {
        return this.#of.number;
    }

    /** Where it stands. */
    state(): QueueState {
        return this.#of.state;
    }

    /**
     * The forge's own word for where it stands: GitHub's state, such as `AWAITING_CHECKS`, or
     * GitLab's status, such as `fresh`.
     */
    said(): string {
        return this.#of.said;
    }

    /**
     * Its place in the queue, the first at `1`, where the forge numbers it: GitHub does, and GitLab
     * lists its train in order, its first ahead, with no number.
     */
    position(): number | undefined {
        return this.#of.position;
    }

    /** When it was handed to the queue. */
    queued(): Moment {
        return this.#of.queued;
    }

    /** How long GitHub reckons until it is merged, in whole seconds, where it says. */
    estimate(): number | undefined {
        return this.#of.estimate;
    }

    /** Who handed it to the queue, where the forge says. */
    by(): Account | undefined {
        return this.#of.by;
    }

    /** The sha of the head of the pull request it holds, on GitHub. */
    head(): string | undefined {
        return this.#of.head;
    }

    /** The web page of its pull request, where the forge names it. */
    url(): string | undefined {
        return this.#of.url;
    }

    /**
     * The branch whose queue it is in, where the forge names it: GitLab does, as it lists every
     * branch's train at once.
     */
    branch(): string | undefined {
        return this.#of.branch;
    }
}

/**
 * The query of one page of the entries of a GitHub branch's merge queue, its first ahead, each who
 * handed it there named with the kind of its account as `type`, as GitHub's REST API writes one,
 * and how many wait in all.
 */
const QUERY =
    'query($owner: String!, $name: String!, $branch: String!, $first: Int!, $after: String) { repository(owner: $owner, name: $name) { mergeQueue(branch: $branch) { entries(first: $first, after: $after) { nodes { position state enqueuedAt estimatedTimeToMerge enqueuer { login type: __typename } headCommit { oid } pullRequest { number url } } pageInfo { hasNextPage endCursor } totalCount } } } }';

/**
 * What GitHub writes of an entry, each member read as what it should be, and made an entry once
 * GitHub is known to list no error.
 */
interface Written {
    readonly position: number;
    readonly state: string;
    readonly enqueued: string;
    readonly estimate: number | undefined;
    readonly by: Account | undefined;
    readonly head: string | undefined;
    readonly pull: { readonly number: number; readonly url: string | undefined } | undefined;
}

/** An entry of GitHub's merge queue, as its GraphQL API describes it. */
function written(node: Node): Written {
    const found = members(node);
    const commit = maybe(found, 'headCommit');
    const pull = maybe(found, 'pullRequest');
    const pulled = pull === undefined ? undefined : members(pull);
    return {
        position: number(found, 'position'),
        state: text(found, 'state'),
        enqueued: text(found, 'enqueuedAt'),
        estimate: maybeNumber(found, 'estimatedTimeToMerge'),
        by: Account.maybe('github', maybe(found, 'enqueuer')),
        head: commit === undefined ? undefined : text(members(commit), 'oid'),
        pull:
            pulled === undefined
                ? undefined
                : { number: number(pulled, 'number'), url: maybeText(pulled, 'url') },
    };
}

/**
 * The entry `read` is, weighed by its pull request's number; none where GitHub names no pull
 * request the token may see, which is weighed and passed over.
 *
 * @throws {ForgeError} `malformed` where the time it was handed to the queue is not one
 */
function entry(read: Written): Weighed<QueueEntry> {
    const queued = at(read.enqueued);
    if (read.pull === undefined) {
        return [new Stamped(String(read.position), undefined), undefined];
    }
    const found = QueueEntry.of({
        number: read.pull.number,
        state: stateOf('github', read.state),
        said: read.state,
        position: read.position,
        queued,
        estimate: read.estimate,
        by: read.by,
        head: read.head,
        url: read.pull.url,
        branch: undefined,
    });
    return [new Stamped(String(found.number()), undefined), found];
}

/** The entries `node`, a GraphQL answer's data, names, where it names them. */
function connection(node: Node): Connection<Written> | undefined {
    const repository = maybe(members(node), 'repository');
    const queue = repository === undefined ? undefined : maybe(members(repository), 'mergeQueue');
    const entries = queue === undefined ? undefined : maybe(members(queue), 'entries');
    return entries === undefined ? undefined : connectionIn(entries, written);
}

/**
 * One page of a GitHub branch's merge queue, and the cursor the next begins after: nothing where
 * GitHub has no such repository, or shows none to the token, which it answers with an error that
 * says so, or the branch has no queue.
 *
 * @throws {ForgeError} where GitHub refuses the page, answers one that is too long or not a page of
 *   entries, or lists other errors, which `declined` says, or `rate_limited` where they are the rate
 *   limit's; and `malformed` where it says there is a next page but names no cursor for it
 */
function page(forge: Forge, response: HttpResponse): Graphed<QueueEntry> | undefined {
    const read = found(forge, response, connection);
    return read === undefined ? undefined : graphedOf(read, entry);
}

/** A merge request on GitLab's merge train, as its REST API lists one. */
function car(node: Node): QueueEntry {
    const found = members(node);
    const request = members(needed(found, 'merge_request'));
    const read = {
        number: number(request, 'iid'),
        url: maybeText(request, 'web_url'),
        by: Account.maybe('gitlab', maybe(found, 'user')),
        status: text(found, 'status'),
        created: text(found, 'created_at'),
        branch: maybeText(found, 'target_branch'),
    };
    return QueueEntry.of({
        number: read.number,
        state: stateOf('gitlab', read.status),
        said: read.status,
        position: undefined,
        queued: at(read.created),
        estimate: undefined,
        by: read.by,
        head: undefined,
        url: read.url,
        branch: read.branch,
    });
}

/** The merge requests one page of GitLab's train lists, and how many. */
function train(_: Forge, body: string): Page<QueueEntry> {
    const found = items(root(body));
    return [found.map(car), found.length];
}

/**
 * The flow that lists what waits in the merge queue of `branch` of `repository`. Its `total` is how
 * many wait: the `totalCount` GitHub's queue answers, and GitLab's count of the train.
 *
 * @internal
 * @throws {ForgeError} `unsupported` on Forgejo, which has no merge queue, and `bad_name` where
 *   `branch` is empty, `.` or `..`, or longer than is read
 */
export function queue(repository: Repository, branch: string): Listing<QueueEntry> {
    const forge = repository.forge();
    if (forge === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    const named = segment(branch);
    const api = repository.api();
    const first = api.readWithin().pageOn(forge);
    if (forge === 'github') {
        // A GitHub repository's path is its owner and its name, parted by its one `/`.
        const path = repository.path();
        const slash = path.indexOf('/');
        const [owner, name] = [path.slice(0, slash), path.slice(slash + 1)];
        return Listing.graphed(api, {
            query: QUERY,
            variables: { owner, name, branch, first, after: null },
            read: page,
        });
    }
    const tail = `/merge_trains/${named}?scope=active&sort=asc&per_page=${String(first)}`;
    return new Listing(api, repository.url() + tail, train);
}
