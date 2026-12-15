/**
 * The building blocks of the forge's calls, for the packages of the forge's families of calls
 * (`@nightworksio/lunarlight-forge-pulls`, `-ci`, `-contents`, `-admin`, `-graphql` and `-events`),
 * each of which reads and asks as the core does, and answers the shared vectors alike. It is no
 * entry for an application: what it holds may change with the core, and an application reaches the
 * forge through `@nightworksio/lunarlight-forge` and the families' packages alone.
 *
 * - Reading an answer: `checked` and `checkedBody` refuse an answer as the forge's, `written` a
 *   write's, and `saidIn` is what its body says; the readers of `read.ts` (`root`, `members`,
 *   `text`, `maybeText`, `number`, `at`, `flag`, …) read its JSON as the Rust crate does, a member
 *   written twice refused and whatever is not as it is read `malformed`; `permissions` reads the
 *   permissions an app is granted or asks for, and `day` a day written `YYYY-MM-DD`, as the core
 *   reads them.
 * - Asking: `get`, `send`, `put`, `patch`, `remove` and `act` make a request below a repository or
 *   an owner, as the core's own calls make them, and `pageSize` is how many items a page of a
 *   listing asks for; `bodyOf` writes a body as the Rust crate does; `numbered`, `segment`,
 *   `escaped` and `queried` put a number or a name into a path or a query as the core does, and
 *   `fullSha` tells a commit's full id, which a write that names a head is held to; `commentsAt`
 *   is where the comments on an issue or a pull request are listed, and `variablesAt` and
 *   `variableAt` where a repository's CI variables are, as the core writes them.
 * - Flows: `Get`, `Create` and `Acting` read one item, make one, or ask for one thing; a `Listing`
 *   is made of a page reader, of a weigher a poll reads back (`Listing.weighing`), or of a GraphQL
 *   connection (`Listing.graphed`, its pages read by `connectionIn` and `graphedOf`); `weighed` and
 *   `changed` weigh an item as a poll does.
 * - A repository's contents: `checkedPath` and `pathSegments` take a file's path as the core does,
 *   `fileAt` reads a file at any reference, and `entries` lists a tree however deep or one
 *   directory; `percentForm` writes a value as a form does, and `utf8` a text as its bytes;
 *   `accepting` asks for another media type, as `GITHUB_RAW` asks GitHub for a file's bytes alone,
 *   and `HEAD` names GitLab's default branch; `githubAlertsBelow` and `groupVulnerabilities` list
 *   the alerts below any URL of GitHub's or any group of GitLab's; `visibilityNamed` and
 *   `visibilityFlagged` read who may see something as the core reads a repository's.
 * - GraphQL: `graphqlRequest` asks a query at the API's GraphQL endpoint, `data`, `found` and
 *   `aliased` read its data as the core's own queries do, an error that says a thing is not there
 *   read as none, `kindOf` names an error's kind and `limited` tells the rate limit's errors from
 *   others; `kept` keeps what a forge said as a refusal keeps it, `compact` writes a node as its
 *   JSON, `worded` reads a tag's message, and `GITLAB_PROJECT` and `globalNumber` read GitLab's
 *   global id of a project.
 */

import { type HttpRequest, replacing } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { Api } from './api.ts';
import { type Members as SentMembers, bodyOf } from './body.ts';
import { Acting } from './flow.ts';
import type { Owner } from './owner.ts';
import type { Repository } from './repository.ts';

export { utf8 } from '@nightworksio/lunarlight-bytes';
export { percentForm } from '@nightworksio/lunarlight-http';

export { weighed, changed, type Page, type Weighed } from './account.ts';
export { githubAlertsBelow } from './alert.ts';
export {
    checked,
    checkedBody,
    declined,
    kept,
    limitedInBody,
    refused,
    saidIn,
    tellsLimit,
    written,
} from './answer.ts';
export { bodyOf, type Members as SentMembers, type Sent } from './body.ts';
export { fullSha } from './branch.ts';
export { compact } from './compact.ts';
export { permissions } from './app.ts';
export { GITHUB_RAW, HEAD, checkedPath, fileAt, pathSegments } from './files.ts';
export { type Reader } from './flow.ts';
export { pageOf, sizedBy, stateOf } from './forge.ts';
export {
    type Connection,
    GITLAB_PROJECT,
    aliased,
    connectionIn,
    data,
    endpoint,
    found,
    globalNumber,
    graphedOf,
    graphqlRequest,
    kindOf,
    limited,
} from './graphql.ts';
export {
    type End,
    type Graph,
    type Graphed,
    type PageReader,
    type Polling,
    type Read,
    type Weigher,
} from './listing.ts';
export { commentsAt } from './keep.ts';
export { day } from './milestone.ts';
export { blank, escaped, marked, numbered, queried, segment } from './names.ts';
export { flagged as visibilityFlagged, named as visibilityNamed } from './owned.ts';
export * from './read.ts';
export { worded } from './tag.ts';
export { entries } from './tree.ts';
export { variableAt, variablesAt } from './variable.ts';
export { groupVulnerabilities } from './vulnerabilities.ts';

/** Where a request is made below: a repository, or an owner. */
type Below = Repository | Owner;

/** A request reading `tail` below `below`, as the core's own reads are made. */
export function get(below: Below, tail: string): HttpRequest {
    return below.api().request('GET', below.url() + tail);
}

/** A request posting `sent` as JSON to `tail` below `below`. */
export function send(below: Below, tail: string, sent: SentMembers): HttpRequest {
    return below.api().request('POST', below.url() + tail, bodyOf(sent));
}

/** A request putting `sent` as JSON at `tail` below `below`. */
export function put(below: Below, tail: string, sent: SentMembers): HttpRequest {
    return below.api().request('PUT', below.url() + tail, bodyOf(sent));
}

/** A request patching `tail` below `below` with `sent` as JSON. */
export function patch(below: Below, tail: string, sent: SentMembers): HttpRequest {
    return below.api().request('PATCH', below.url() + tail, bodyOf(sent));
}

/** A request deleting `tail` below `below`. */
export function remove(below: Below, tail: string): HttpRequest {
    return below.api().request('DELETE', below.url() + tail);
}

/** The flow that posts to `tail` below `below`, with no body, as a rerun is asked for. */
export function act(below: Below, tail: string): Acting {
    return new Acting(below.forge(), below.api().request('POST', below.url() + tail));
}

/** How many items a page of a listing of `api`'s asks for, within its limits. */
export function pageSize(api: Api): number {
    return api.readWithin().pageOn(api.forge());
}

/** `request`, asking for the media type `media` alone in place of the forge's JSON. */
export function accepting(request: HttpRequest, media: string): HttpRequest {
    return replacing(request, 'Accept', SecretText.of(media));
}
