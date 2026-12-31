// The move of a GitHub branch from the commit it is expected at to one made on it, and what is known
// of it where GitHub does not say it was made.
//
// GitHub's GraphQL API compares the branch itself: `updateRefs` moves a reference from its
// `beforeOid` alone. The REST API's move of a reference has no such member: it takes any commit the
// new one follows on from, so it would move a branch set back to an older commit as well.
//
// An answer that does not say the branch moved is no proof that it did not: a gateway answers `502`
// to a request the server behind it finished. So the branch is read after it, and where it is says
// what became of the move.

import type { HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';

import { HEADS } from './branch.ts';
import { ForgeError } from './error.ts';
import { data, found, graphqlRequest } from './graphql.ts';
import { malformed, maybe, members, needed, text } from './read.ts';
import type { Repository } from './repository.ts';

/**
 * The query of the repository's node id, which its reference is moved by, and of the commit its
 * branch is at.
 */
const READ =
    'query($owner: String!, $name: String!, $ref: String!) { ' +
    'repository(owner: $owner, name: $name) { id ref(qualifiedName: $ref) { target { oid } } } }';

/**
 * The mutation that moves a reference from the commit it is expected at. It answers nothing of the
 * reference, so its one field is asked.
 */
const MOVE =
    'mutation($input: UpdateRefsInput!) { updateRefs(input: $input) { clientMutationId } }';

/** The repository by its node id, and the commit its branch is at, where the branch is there. */
interface Standing {
    readonly id: string;
    readonly at: string | undefined;
}

/**
 * The read of `repository`'s node id and of where `branch` is.
 *
 * @internal
 */
export function readStanding(repository: Repository, branch: string): HttpRequest {
    const path = repository.path();
    const variables = {
        owner: path.slice(0, path.indexOf('/')),
        name: path.slice(path.indexOf('/') + 1),
        ref: HEADS + branch,
    };
    return graphqlRequest(repository.api(), READ, variables).with({ repeatable: true });
}

/**
 * What `response` answers {@link readStanding} with.
 *
 * @internal
 * @throws {ForgeError} `missing` where GitHub shows the token no such repository, and as a query of
 *   the GraphQL API is refused
 */
export function standing(response: HttpResponse): Standing {
    const read = found('github', response, (node): Standing | undefined => {
        const repository = maybe(members(node), 'repository');
        if (repository === undefined) {
            return undefined;
        }
        const held = members(repository);
        const id = text(held, 'id');
        const reference = maybe(held, 'ref');
        const at =
            reference === undefined
                ? undefined
                : text(members(needed(members(reference), 'target')), 'oid');
        return { id, at };
    });
    if (read === undefined) {
        throw new ForgeError('missing');
    }
    return read;
}

/**
 * The move of `branch` of `repository`, whose node id is `id`, from `head` alone to `commit`, which
 * follows on from it unless `force` says it may be any commit: `beforeOid` keeps the move to a
 * branch still at `head` either way.
 *
 * @internal
 */
export function moveFrom(
    repository: Repository,
    id: string,
    branch: string,
    head: string,
    commit: string,
    force = false,
): HttpRequest {
    const update = { name: HEADS + branch, beforeOid: head, afterOid: commit, force };
    const input = { repositoryId: id, refUpdates: [update] };
    return graphqlRequest(repository.api(), MOVE, { input });
}

/**
 * Why `response` does not say that {@link moveFrom} moved the branch, or nothing where it does.
 *
 * @internal
 */
export function moveUnsaid(response: HttpResponse): ForgeError | undefined {
    try {
        const moved = data('github', response, (node) => {
            const payload = maybe(members(node), 'updateRefs');
            return payload === undefined ? undefined : members(payload);
        });
        return moved === undefined ? malformed() : undefined;
    } catch (error) {
        // All that reading an answer throws.
        return error as ForgeError;
    }
}

/**
 * The commit where the move from `head` to it, which GitHub answered with `unsaid`, was made, as
 * `response` to {@link readStanding} says where the branch is.
 *
 * @internal
 * @throws {ForgeError} `conflict` where the branch is at another commit than these two, `missing`
 *   where it is not there, and `unsaid` where it is still at `head`, or was not read either
 */
export function moveSettled(
    head: string,
    commit: string,
    unsaid: ForgeError,
    response: HttpResponse,
): string {
    let at: string | undefined;
    try {
        ({ at } = standing(response));
    } catch {
        // A read refused says nothing of the branch.
        throw unsaid;
    }
    if (at === commit) {
        return commit;
    }
    if (at === undefined) {
        throw new ForgeError('missing');
    }
    throw at === head ? unsaid : new ForgeError('conflict');
}
