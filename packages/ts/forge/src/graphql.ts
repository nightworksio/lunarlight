// What a forge is asked through its GraphQL API: GitHub's merge queue, which its GraphQL API alone
// takes, GitLab's vulnerabilities, whose REST listing GitLab deprecated, and an owner's
// repositories, each page of them in one query. A query is a request and an answer as a REST call
// is, sent with the same headers and token, and a connection is read a page at a time by the cursor
// each page ends at.

import {
    type HttpRequest,
    type HttpResponse,
    graphqlEndpoint,
    rateLimitRemainingOf,
    retryAfterOf,
} from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';
import { Secret } from '@nightworksio/lunarlight-secret';

import type { Weighed } from './account.ts';
import type { Api } from './api.ts';
import { checked, declined, limitedInBody, tellsLimit } from './answer.ts';
import { type Members, bodyOf } from './body.ts';
import { compact } from './compact.ts';
import type { Forge } from './forge.ts';
import type { Graphed } from './listing.ts';
import {
    digits,
    items,
    lastIn,
    listed,
    malformed,
    maybe,
    maybeNumber,
    maybeText,
    members,
    needFlag,
    needed,
    root,
    textIn,
} from './read.ts';

/**
 * The type of the error GitHub's GraphQL API lists where its rate limit refused a query, which it
 * answers with `200`.
 */
export const GRAPHQL_RATE_LIMITED = 'RATE_LIMITED';

/**
 * Where a GraphQL answer's body says {@link GRAPHQL_RATE_LIMITED}: the `type` of an error among
 * those it lists. It is a path of keys as a hint of the pace package takes one, so a caller that
 * paces its requests is told of the refusal by the same words this package reads it by:
 * `Hint.rateLimited(GRAPHQL_RATE_LIMITED_AT, GRAPHQL_RATE_LIMITED)`.
 */
export const GRAPHQL_RATE_LIMITED_AT: readonly string[] = ['errors', 'type'];

/**
 * The endpoint beside `api`'s REST API, as the http package writes one where the API's version
 * would be: a GitHub Enterprise Server's `https://ghe.example/api/v3` answers GraphQL at
 * `https://ghe.example/api/graphql`, and api.github.com and a GHE.com tenant's
 * `https://api.acme.ghe.com` at `/graphql`; a GitLab's `https://git.example/api/v4` at
 * `https://git.example/api/graphql`. One the caller put elsewhere, through `Api.graphqlAt`, is where
 * it put it.
 */
export function endpoint(api: Api): string {
    return (
        api.graphqlEndpoint() ?? graphqlEndpoint(api.base(), api.forge() === 'gitlab' ? 'v4' : 'v3')
    );
}

/** The request asking `api`'s GraphQL endpoint `query` with `variables`. */
export function graphqlRequest(api: Api, query: string, variables: Members): HttpRequest {
    return api.request('POST', endpoint(api), bodyOf({ query, variables }));
}

/**
 * The request asking `api`'s GraphQL endpoint the mutation `query` with `variables` that hold what
 * a file holds, sealed: shown by its length alone where bodies are shown, since a file may hold
 * anything, a credential among it.
 */
export function sealedGraphqlRequest(api: Api, query: string, variables: Members): HttpRequest {
    return api.request('POST', endpoint(api), Secret.of(bodyOf({ query, variables })));
}

/**
 * The data `forge` answered, read by `read`, where it listed no error: none where it says nothing.
 * The data is read before the errors are, as a member of the answer that is not what it should be
 * is `malformed` whatever else it holds.
 *
 * @throws {ForgeError} as any answer is refused; `malformed` where the body is not a GraphQL
 *   answer of what `read` reads; `rate_limited` where it lists errors that are the rate limit's,
 *   as {@link limited} tells, with how long until it resets where the forge said; and `declined`
 *   where it lists any other errors. Each says the message of every error, as its text, or as its
 *   JSON where it is not one, joined by `; `
 */
export function data<T>(
    forge: Forge,
    response: HttpResponse,
    read: (node: Node) => T,
): T | undefined {
    return answered(forge, response, read, 'refused');
}

/**
 * The data a query of one thing answered, as {@link data} reads it: none where the forge says the
 * thing the query asks of is not there, as GitHub answers a `repository` it has no such one of, or
 * shows none of to the token, with `null` and an error of the type `NOT_FOUND` at that field. A
 * listing reads that as it reads a repository answered `null`: nothing on its first page, and gone
 * on a later one.
 *
 * @throws {ForgeError} as {@link data} says, where any error it lists is another, or is at a field
 *   below the query's own
 */
export function found<T>(
    forge: Forge,
    response: HttpResponse,
    read: (node: Node) => T,
): T | undefined {
    return answered(forge, response, read, 'one');
}

/**
 * The data a query of several things, each under an alias, answered, as {@link data} reads it:
 * where GitHub says one of them is not there, with `null` at its alias and an error of the type
 * `NOT_FOUND` at it, the others are read all the same, and that one is the `null` at its alias.
 *
 * @internal
 * @throws {ForgeError} as {@link data} says, where any error it lists is another, or is at a field
 *   below an alias
 */
export function aliased<T>(
    forge: Forge,
    response: HttpResponse,
    read: (node: Node) => T,
): T | undefined {
    return answered(forge, response, read, 'aliased');
}

/**
 * What an error that says a field the query asks of is not there is taken for: an error as any
 * other, the query's one thing not there, or one of several things under aliases not there, beside
 * the others.
 */
type Gone = 'refused' | 'one' | 'aliased';

/**
 * The data `forge` answered, as {@link data} reads it, and an error that says a field the query asks
 * of is not there taken as `gone` says.
 */
function answered<T>(
    forge: Forge,
    response: HttpResponse,
    read: (node: Node) => T,
    gone: Gone,
): T | undefined {
    const envelope = members(root(checked(forge, response)));
    const given = maybe(envelope, 'data');
    const answer = given === undefined ? undefined : read(given);
    const errors = listed(envelope, 'errors');
    if (errors.length === 0) {
        return answer;
    }
    if (gone !== 'refused' && errors.every(notThere)) {
        return gone === 'one' ? undefined : answer;
    }
    const said = errors.flatMap((error) => {
        // Each error is read as any JSON is, its `message` the last it writes.
        const message = lastIn(error, 'message');
        if (message === undefined) {
            return [];
        }
        return [message.kind === 'string' ? textIn(message) : compact(message)];
    });
    if (limited(forge, response, errors)) {
        throw limitedInBody(response, said.join('; '));
    }
    throw declined(response.status, said.join('; '));
}

/** The type of the error GitHub's GraphQL API lists where what a field names is not there. */
const NOT_FOUND = 'NOT_FOUND';

/**
 * Whether `error` says the field the query asks of is not there: of the type `NOT_FOUND`, at a path
 * of that one field. One at a field below it says a part of the thing is not there, which is no
 * answer of it.
 */
function notThere(error: Node): boolean {
    const path = lastIn(error, 'path');
    return (
        textOf(error, 'type') === NOT_FOUND &&
        path?.kind === 'array' &&
        path.children.length === 1 &&
        path.children[0]?.kind === 'string'
    );
}

/**
 * Whether `errors`, which `response` lists beside a success's status, are the forge's rate limit
 * refusing the query: one of them is of the type {@link GRAPHQL_RATE_LIMITED}, as GitHub writes its
 * primary limit's, or on GitHub says in its message that a rate limit was exceeded, as GitHub
 * writes its secondary limit's; or the answer asks to retry after a while, or says that no request
 * is left, and no error names a kind of its own that is not the rate limit's. GitHub answers a
 * query its limit refused with `200` and these errors, where a REST call is answered `403` or
 * `429`, which `checked` reads alike; but the fields say no request is left on any answer, and an
 * error that names its kind, as a field that is not there or a repository the token may not see
 * does, is that error and not the limit, which would wait for nothing.
 *
 * @internal
 */
export function limited(forge: Forge, response: HttpResponse, errors: readonly Node[]): boolean {
    const told = errors.some((error) => {
        const message = textOf(error, 'message');
        return (
            textOf(error, 'type') === GRAPHQL_RATE_LIMITED ||
            (message !== undefined && tellsLimit(forge, message))
        );
    });
    const other = errors.some((error) => {
        const kind = kindOf(error);
        return kind !== undefined && kind !== GRAPHQL_RATE_LIMITED;
    });
    const waits = retryAfterOf(response) !== undefined || rateLimitRemainingOf(response) === 0n;
    return told || (waits && !other);
}

/**
 * The kind an error names itself by: its `type`, as GitHub writes one, or else the `code` of its
 * `extensions`, as GraphQL's convention has a server write one and GitHub writes a query it cannot
 * run.
 *
 * @internal
 */
export function kindOf(error: Node): string | undefined {
    const extensions = lastIn(error, 'extensions');
    const code = extensions === undefined ? undefined : textOf(extensions, 'code');
    return textOf(error, 'type') ?? code;
}

/** The text an error writes as its `key`, the last of them, where it writes one. */
function textOf(error: Node, key: string): string | undefined {
    const value = lastIn(error, key);
    return value?.kind === 'string' ? textIn(value) : undefined;
}

/**
 * One page of a GraphQL connection, as GitHub and GitLab write one: its nodes, each read as what it
 * should be, whether it says there is a next page, and the cursor the next begins after.
 *
 * @internal
 */
export interface Connection<W> {
    readonly nodes: readonly W[];
    readonly next: boolean;
    readonly cursor: string | undefined;
    /** How many the connection holds, where the query asks for its `totalCount`. */
    readonly total?: number | undefined;
}

/**
 * The connection `node` is, each of its nodes read by `read`.
 *
 * @internal
 */
export function connectionIn<W>(node: Node, read: (node: Node) => W): Connection<W> {
    const page = members(node);
    const nodes = items(needed(page, 'nodes')).map(read);
    const info = members(needed(page, 'pageInfo'));
    const next = needFlag(info, 'hasNextPage');
    return {
        nodes,
        next,
        cursor: maybeText(info, 'endCursor'),
        total: maybeNumber(page, 'totalCount'),
    };
}

/**
 * The page `connection` is as a listing reads it, each node made by `make`, the cursor the next
 * page begins after, where the connection says there is one, and how many it holds, where it says.
 *
 * @internal
 * @throws {ForgeError} as `make` refuses a node, and `malformed` where the connection says there is
 *   a next page but names no cursor for it
 */
export function graphedOf<W, T>(
    connection: Connection<W>,
    make: (written: W) => Weighed<T>,
): Graphed<T> {
    const weighed = connection.nodes.map(make);
    if (connection.next && connection.cursor === undefined) {
        throw malformed();
    }
    const after = connection.next ? connection.cursor : undefined;
    return { weighed, after, total: connection.total };
}

/**
 * What a GitLab project's global id is written after, its number following.
 *
 * @internal
 */
export const GITLAB_PROJECT = 'gid://gitlab/Project/';

/**
 * The number GitLab's global id `id` of a thing of the kind `prefix` names, such as
 * `gid://gitlab/Project/` for a project.
 *
 * @internal
 * @throws {ForgeError} `malformed` where it is no global id of that kind, or its number is larger
 *   than 2^53 − 1
 */
export function globalNumber(id: string, prefix: string): number {
    if (!id.startsWith(prefix)) {
        throw malformed();
    }
    return digits(id.slice(prefix.length));
}
