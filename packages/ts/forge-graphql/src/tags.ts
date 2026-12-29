// A repository's tags, the newest first on every forge: GitHub's through its GraphQL API, which alone
// lists them otherwise than by name.

import {
    type Forge,
    type HttpResponse,
    Listing,
    type Repository,
    type Tag,
} from '@nightworksio/lunarlight-forge';
import { connectionIn, found, graphedOf } from '@nightworksio/lunarlight-forge/family/graphql';
import { maybe, members, text } from '@nightworksio/lunarlight-forge/family/read';
import { type Graphed, Stamped } from '@nightworksio/lunarlight-forge/family/listing';

import { hubRef } from './batch.ts';

/**
 * The query of one page of a repository's tags, by when the commit each points at was committed, the
 * newest first, with what a full batch asks of one.
 */
const QUERY =
    'query($owner: String!, $name: String!, $first: Int!, $after: String) { repository(owner: $owner, name: $name) { refs(refPrefix: "refs/tags/", first: $first, after: $after, orderBy: {field: TAG_COMMIT_DATE, direction: DESC}) { nodes { name target { __typename oid ... on Commit { committedDate } ... on Tag { message tagger { date } target { __typename oid ... on Commit { committedDate } } } } } pageInfo { hasNextPage endCursor } } } }';

/**
 * The tags one page `response` answers lists, each weighed by its name, one GitHub names nothing it
 * points at of weighed and left out.
 */
function page(forge: Forge, response: HttpResponse): Graphed<Tag> | undefined {
    const read = found(forge, response, (node) => {
        const holder = maybe(members(node), 'repository');
        const refs = holder === undefined ? undefined : maybe(members(holder), 'refs');
        return refs === undefined ? undefined : connectionIn(refs, members);
    });
    return read === undefined
        ? undefined
        : graphedOf(read, (tag) => [new Stamped(text(tag, 'name'), undefined), hubRef(tag)[0]]);
}

/**
 * The flow that lists `repository`'s tags the newest first, so that a caller that looks for the
 * latest reads a page, and a poll of it, `Listing.readBack`, stops at a page that holds a name the
 * poll before read, on every forge alike.
 *
 * GitHub's are by when the commit each points at was committed, through its GraphQL API, which a
 * token with no access to it is refused by. A name says nothing of when it was pushed: a tag pushed
 * today of a commit older than a page of others is listed past that page, where a poll does not find
 * it, and nothing says so. A poll of `Repository.tags` finds every one, as it reads GitHub's whole.
 *
 * GitLab's are those last changed first and Forgejo's the newest first, as `Repository.tags` lists
 * them.
 */
export function tagsNewestFirst(repository: Repository): Listing<Tag> {
    if (repository.forge() !== 'github') {
        return repository.tags();
    }
    const path = repository.path();
    const at = path.indexOf('/');
    const api = repository.api();
    return Listing.graphed(api, {
        query: QUERY,
        variables: {
            owner: path.slice(0, at),
            name: path.slice(at + 1),
            first: api.readWithin().pageOn('github'),
            after: null,
        },
        read: page,
        polled: true,
        newestFirst: true,
    });
}
