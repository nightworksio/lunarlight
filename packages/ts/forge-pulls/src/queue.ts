// A merge queue past what the core lists of it: GitLab's merge trains read whole and the car of
// one merge request, and what a forge's GraphQL API is asked besides its entries: whether a pull
// request waits in GitHub's queue, and whether the API takes a mutation, as a server older than
// the merge queue does not.

import {
    type Api,
    type Flow,
    type Forge,
    ForgeError,
    Get,
    type HttpRequest,
    type HttpResponse,
    Listing,
    QueueEntry,
    type Repository,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-forge';
import { blank, get, numbered } from '@nightworksio/lunarlight-forge/family/ask';
import { data, graphqlRequest } from '@nightworksio/lunarlight-forge/family/graphql';
import { pageSize } from '@nightworksio/lunarlight-forge/family/listing';
import {
    bodyText,
    items,
    listed,
    maybe,
    maybeText,
    members,
    needFlag,
    root,
    text,
} from '@nightworksio/lunarlight-forge/family/read';

import type { Node } from './node.ts';

/** What reads a GraphQL answer: the one thing asked of, or nothing where it is not there. */
type Read<T> = (forge: Forge, response: HttpResponse) => T | undefined;

/** The type of the error GitHub's GraphQL API lists where what a field names is not there. */
const NOT_FOUND = 'NOT_FOUND';

/**
 * Whether `response` says that what the query asks of is not there: a success whose every error is
 * of the type {@link NOT_FOUND}, at whichever field, as GitHub answers a repository, or a pull
 * request in one, that it has no such one of. An answer that is no such list of errors says not.
 */
function notThere(response: HttpResponse): boolean {
    const { status, body } = response;
    if (status < 200 || status >= 300 || body === null) {
        return false;
    }
    try {
        const errors = listed(members(root(bodyText(body))), 'errors');
        return (
            errors.length > 0 &&
            errors.every((error) => maybeText(members(error), 'type') === NOT_FOUND)
        );
    } catch {
        return false;
    }
}

/**
 * The flow that asks a forge's GraphQL API one thing, and reads its answer: it, or nothing where
 * what it asks of is not there, or the forge shows none of it to the token.
 */
export class Asking<T> implements Flow<T | undefined> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;
    readonly #read: Read<T>;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest, read: Read<T>) {
        this.#forge = forge;
        this.#request = request;
        this.#read = read;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} as the forge refuses the query, and `declined` where its answer lists
     *   errors other than that what it asks of is not there, each saying why; `rate_limited` where
     *   they are the rate limit's
     */
    answer(response: HttpResponse): Step<T | undefined> {
        if (response.status === 404 || notThere(response)) {
            return { act: 'done', found: undefined };
        }
        return { act: 'done', found: this.#read(this.#forge, response) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<T | undefined> {
        return run(this, send);
    }
}

/** The query of whether a pull request waits in GitHub's merge queue. */
const IN_QUEUE =
    'query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { isInMergeQueue } } }';

/** Whether the pull request {@link IN_QUEUE} asks of, in its data `node`, waits in the queue. */
function inQueue(node: Node): boolean | undefined {
    const repository = maybe(members(node), 'repository');
    const pull = repository === undefined ? undefined : maybe(members(repository), 'pullRequest');
    return pull === undefined ? undefined : needFlag(members(pull), 'isInMergeQueue');
}

/** The query of the mutations a GraphQL API takes, by their names. */
const MUTATIONS = 'query { __type(name: "Mutation") { fields { name } } }';

/**
 * Whether the schema {@link MUTATIONS} answers, its data `node`, takes the mutation `name`: not
 * where it has no type of mutations, or that type names no fields.
 */
function takes(node: Node, name: string): boolean {
    const typing = maybe(members(node), '__type');
    const fields = typing === undefined ? undefined : maybe(members(typing), 'fields');
    const names =
        fields === undefined ? [] : items(fields).map((field) => text(members(field), 'name'));
    return names.includes(name);
}

/**
 * The flow that asks whether `repository`'s pull request `number` waits in GitHub's merge queue,
 * its `isInMergeQueue`: nothing where there is no such pull request.
 *
 * @throws {ForgeError} `unsupported` but on GitHub: GitLab tells it by the {@link car} of the merge
 *   request, and Forgejo has no queue; and `bad_name` where `number` is no whole number of none or
 *   more up to `MOST_NUMBER`
 */
export function inMergeQueue(repository: Repository, number: number): Asking<boolean> {
    if (repository.forge() !== 'github') {
        throw new ForgeError('unsupported');
    }
    numbered(number);
    // A GitHub repository's path is its owner and its name, parted by its one `/`.
    const path = repository.path();
    const slash = path.indexOf('/');
    const variables = { owner: path.slice(0, slash), name: path.slice(slash + 1), number };
    const request = graphqlRequest(repository.api(), IN_QUEUE, variables);
    return new Asking(repository.forge(), request, (forge, response) =>
        data(forge, response, inQueue),
    );
}

/**
 * The flow that asks whether `api`'s GraphQL schema takes the mutation `name`, as its
 * introspection lists the mutations: a GitHub Enterprise Server older than the merge queue takes no
 * `enqueuePullRequest`. Nothing where the API answers no schema.
 *
 * @throws {ForgeError} `unsupported` on Forgejo, which has no GraphQL API, and `bad_name` where
 *   `name` is blank
 */
export function graphqlTakes(api: Api, name: string): Asking<boolean> {
    if (api.forge() === 'forgejo') {
        throw new ForgeError('unsupported');
    }
    if (blank(name)) {
        throw new ForgeError('bad_name');
    }
    const request = graphqlRequest(api, MUTATIONS, {});
    return new Asking(api.forge(), request, (forge, response) =>
        data(forge, response, (node) => takes(node, name)),
    );
}

/**
 * The flow that lists the merge requests on every one of GitLab's merge trains of `repository`,
 * those still on them, the first to have joined ahead: each names its branch, and none its place,
 * which is among those of its branch alone.
 *
 * @throws {ForgeError} `unsupported` on GitHub, whose merge queue the core's `queue` lists a branch
 *   at a time, and on Forgejo, which has none
 */
export function mergeTrains(repository: Repository): Listing<QueueEntry> {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const size = String(pageSize(repository.api()));
    const url = `${repository.url()}/merge_trains?scope=active&sort=asc&per_page=${size}`;
    return new Listing(repository.api(), url, (_, body) => {
        const cars = items(root(body)).map((node) => QueueEntry.car(node));
        return [cars, cars.length];
    });
}

/**
 * The flow that reads the car of `repository`'s merge request `number` on its GitLab merge train:
 * nothing where it is on none.
 *
 * @throws {ForgeError} `unsupported` but on GitLab, and `bad_name` where `number` is no whole
 *   number of none or more up to `MOST_NUMBER`
 */
export function car(repository: Repository, number: number): Get<QueueEntry> {
    if (repository.forge() !== 'gitlab') {
        throw new ForgeError('unsupported');
    }
    const tail = `/merge_trains/merge_requests/${numbered(number)}`;
    return new Get(repository.forge(), get(repository, tail), (_, body) =>
        QueueEntry.car(root(body)),
    );
}
