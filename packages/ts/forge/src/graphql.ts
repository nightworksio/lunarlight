// What a forge offers through its GraphQL API alone: GitHub's merge queue, and GitLab's
// vulnerabilities, whose REST listing GitLab deprecated. A query is a request and an answer as a
// REST call is, sent with the same headers and token.

import type { HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';
import type { Node } from '@nightworksio/lunarlight-json';

import type { Api } from './api.ts';
import { checked, declined } from './answer.ts';
import { type Members, bodyOf } from './body.ts';
import { compact } from './compact.ts';
import type { Forge } from './forge.ts';
import { listed, maybe, members, root, textIn } from './read.ts';

/**
 * The endpoint beside `api`'s REST API: a GitHub Enterprise Server's `https://ghe.example/api/v3`
 * answers GraphQL at `https://ghe.example/api/graphql`, and api.github.com and a GHE.com tenant's
 * `https://api.acme.ghe.com` at `/graphql`; a GitLab's `https://git.example/api/v4` at
 * `https://git.example/api/graphql`.
 */
export function endpoint(api: Api): string {
    const base = api.base();
    const version = api.forge() === 'gitlab' ? '/v4' : '/v3';
    const above = base.endsWith(version) ? base.slice(0, -version.length) : base;
    return `${above}/graphql`;
}

/** The request asking `api`'s GraphQL endpoint `query` with `variables`. */
export function graphqlRequest(api: Api, query: string, variables: Members): HttpRequest {
    return api.request('POST', endpoint(api), bodyOf({ query, variables }));
}

/**
 * The data `forge` answered, read by `read`, where it listed no error: none where it says nothing.
 * The data is read before the errors are, as a member of the answer that is not what it should be
 * is `malformed` whatever else it holds.
 *
 * @throws {ForgeError} as any answer is refused; `malformed` where the body is not a GraphQL
 *   answer of what `read` reads; and `declined` where it lists errors, saying the message of
 *   each, as its text, or as its JSON where it is not one, joined by `; `
 */
export function data<T>(
    forge: Forge,
    response: HttpResponse,
    read: (node: Node) => T,
): T | undefined {
    const found = members(root(checked(forge, response)), ['data', 'errors']);
    const given = maybe(found, 'data');
    const answered = given === undefined ? undefined : read(given);
    const errors = listed(found, 'errors');
    if (errors.length === 0) {
        return answered;
    }
    const said = errors.flatMap((error) => {
        // Each error is read as any JSON is, its `message` the last it writes.
        const message =
            error.kind === 'object'
                ? error.children.findLast((member) => member.name() === 'message')
                : undefined;
        if (message === undefined) {
            return [];
        }
        return [message.kind === 'string' ? textIn(message) : compact(message)];
    });
    throw declined(response.status, said.join('; '));
}
