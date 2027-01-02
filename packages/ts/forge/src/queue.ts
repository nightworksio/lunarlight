// A pull request handed to its forge's merge queue, or taken out of it: GitHub's merge queue,
// which its GraphQL API alone takes, and GitLab's merge trains. Forgejo has no queue.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import { checked, checkedBody, declined, refused } from './answer.ts';
import { bodyOf } from './body.ts';
import { fullSha } from './branch.ts';
import { compact } from './compact.ts';
import { ForgeError } from './error.ts';
import { data, graphqlRequest } from './graphql.ts';
import { numbered } from './names.ts';
import { malformed, maybe, maybeNumber, maybeText, members, root, text, textIn } from './read.ts';
import type { Repository } from './repository.ts';

/**
 * The mutation handing a pull request to GitHub's merge queue, naming the head GitHub must find on
 * it.
 */
const ENQUEUE =
    'mutation($id: ID!, $head: GitObjectID!) { enqueuePullRequest(input: { pullRequestId: $id, expectedHeadOid: $head }) { mergeQueueEntry { id } } }';

/** The mutation taking a pull request out of GitHub's merge queue. */
const DEQUEUE =
    'mutation($id: ID!) { dequeuePullRequest(input: { id: $id }) { mergeQueueEntry { id } } }';

/**
 * GitLab's cancel of a merge request's automatic merge, which takes it off its merge train too:
 * GitLab 19.5 and later answer it.
 */
const CANCEL = 'cancel_auto_merge';

/**
 * The cancel {@link CANCEL} replaced, which a GitLab before 19.5 answers, and which says in its
 * body whether it cancelled anything.
 */
const OLDER_CANCEL = 'cancel_merge_when_pipeline_succeeds';

/**
 * The statuses a GitLab answers a call it does not route with, by which one older than
 * {@link CANCEL} is told.
 */
const UNROUTED: ReadonlySet<number> = new Set([404, 405]);

/** What {@link OLDER_CANCEL} says where it cancelled the merge. */
const CANCELLED = 'success';

/**
 * Where a {@link Queueing} stands: GitHub's pull request is read for the id its GraphQL API names
 * it by (`node`), or its mutation is sent (`mutation`); GitLab's merge request is added to its
 * train (`added`), or its automatic merge is cancelled (`cancel`), or cancelled the older way
 * (`older_cancel`).
 */
type Stage = 'node' | 'mutation' | 'added' | 'cancel' | 'older_cancel';

/**
 * The flow that hands a pull request to its forge's merge queue, or takes it out of it, and reads
 * only whether the forge did.
 */
export class Queueing implements Flow<undefined> {
    readonly #repository: Repository;
    readonly #number: number;
    readonly #head: string | undefined;
    #node: string | undefined;
    #stage: Stage = 'node';

    /** @internal */
    constructor(repository: Repository, number: number, head: string | undefined) {
        this.#repository = repository;
        this.#number = number;
        this.#head = head;
    }

    /**
     * The same flow, of the pull request GitHub's GraphQL API names `id`, as a detailed read of the
     * pull request names it: GitHub's is sent its mutation at once, with no read of the pull request
     * first. GitLab's is the same flow, as GitLab names a merge request by its number alone.
     */
    withNode(id: string): this {
        if (this.#repository.forge() === 'github') {
            this.#node = id;
        }
        return this;
    }

    /**
     * GitHub's pull request sent its mutation at once where its node is known, else read for its
     * node first; GitLab's merge request added to its merge train at the head, or its merge
     * cancelled where none is given.
     */
    start(): HttpRequest {
        const api = this.#repository.api();
        const below = this.#repository.url();
        const head = this.#head;
        if (this.#node !== undefined) {
            this.#stage = 'mutation';
            return this.#mutation(this.#node);
        }
        if (this.#repository.forge() !== 'gitlab') {
            this.#stage = 'node';
            return api.request('GET', `${below}/pulls/${String(this.#number)}`);
        }
        if (head === undefined) {
            this.#stage = 'cancel';
            return this.#cancel(CANCEL);
        }
        this.#stage = 'added';
        const body = bodyOf({ sha: head, auto_merge: true });
        const url = `${below}/merge_trains/merge_requests/${String(this.#number)}`;
        return api.request('POST', url, body);
    }

    /**
     * @throws {ForgeError} `missing` where the pull request is not there, or the token may not see
     *   it, with what the forge said of it; `declined` where GitHub's GraphQL API lists errors, or GitLab's older cancel says it
     *   cancelled nothing, each saying why; and as the forge refuses otherwise
     */
    answer(response: HttpResponse): Step<undefined> {
        const forge = this.#repository.forge();
        const { status } = response;
        if (this.#stage === 'cancel' && UNROUTED.has(status)) {
            this.#stage = 'older_cancel';
            return { act: 'send', request: this.#cancel(OLDER_CANCEL) };
        }
        if (status === 404) {
            throw new ForgeError('missing', {
                status,
                answered: refused(forge, response).answered,
            });
        }
        switch (this.#stage) {
            case 'node': {
                const id = text(members(root(checked(forge, response))), 'node_id');
                this.#stage = 'mutation';
                return { act: 'send', request: this.#mutation(id) };
            }
            case 'mutation': {
                const entry = data(forge, response, mutated);
                if (entry !== true) {
                    throw malformed();
                }
                return { act: 'done', found: undefined };
            }
            case 'older_cancel':
                return olderCancelled(checked(forge, response), status);
            default:
                checkedBody(forge, response);
                return { act: 'done', found: undefined };
        }
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<undefined> {
        return run(this, send);
    }

    /** The request GitLab cancels the merge request's automatic merge with, by `call`. */
    #cancel(call: string): HttpRequest {
        const url = `${this.#repository.url()}/merge_requests/${String(this.#number)}/${call}`;
        return this.#repository.api().request('POST', url);
    }

    /** The mutation that hands the pull request GitHub names `id` to the queue, or takes it out. */
    #mutation(id: string): HttpRequest {
        const api = this.#repository.api();
        const head = this.#head;
        return head === undefined
            ? graphqlRequest(api, DEQUEUE, { id })
            : graphqlRequest(api, ENQUEUE, { id, head });
    }
}

/**
 * Whether GitHub's mutation, its data `node`, names the entry of the queue it acted on: its
 * `enqueuePullRequest`, or else its `dequeuePullRequest`, each read where it is written.
 */
function mutated(node: Node): boolean {
    const found = members(node);
    const entries = [maybe(found, 'enqueuePullRequest'), maybe(found, 'dequeuePullRequest')].map(
        (entry) => {
            if (entry === undefined) {
                return undefined;
            }
            return maybe(members(entry), 'mergeQueueEntry') !== undefined;
        },
    );
    return entries.find((entry) => entry !== undefined) ?? false;
}

/**
 * What GitLab's older cancel answered as `body` beside `status`: whether it cancelled, why not, or
 * the merge request it cancelled the merge of.
 *
 * @throws {ForgeError} `declined` where it says it did not cancel, saying why, and `malformed`
 *   where it says neither
 */
function olderCancelled(body: string, status: number): Step<undefined> {
    const found = members(root(body));
    const said = maybeText(found, 'status');
    const message = maybe(found, 'message');
    const iid = maybeNumber(found, 'iid');
    if (said === CANCELLED || (said === undefined && iid !== undefined)) {
        return { act: 'done', found: undefined };
    }
    if (said === undefined) {
        throw malformed();
    }
    let why = '';
    if (message !== undefined) {
        why = message.kind === 'string' ? textIn(message) : compact(message);
    }
    throw declined(status, why);
}

/**
 * The number of a pull request of `repository` handed to the queue, where its forge has one.
 *
 * @throws {ForgeError} `unsupported` on Forgejo, and `bad_name` where `number` is no whole number
 *   of none or more up to `MOST_NUMBER`
 */
function queued(repository: Repository, number: number): number {
    if (repository.forge() === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    numbered(number);
    return number;
}

/**
 * The flow that hands `repository`'s pull request `number` to its queue, on the condition that its
 * head is `head`.
 *
 * @internal
 */
export function enqueue(repository: Repository, number: number, head: string): Queueing {
    queued(repository, number);
    if (!fullSha(head)) {
        throw new ForgeError('bad_name');
    }
    return new Queueing(repository, number, head);
}

/**
 * The flow that takes `repository`'s pull request `number` out of its queue.
 *
 * @internal
 */
export function dequeue(repository: Repository, number: number): Queueing {
    return new Queueing(repository, queued(repository, number), undefined);
}
