/**
 * The requests below a repository or an owner, for the packages of the forge's families of calls,
 * which ask as the core does: it is no entry for an application, and what it holds may change with
 * the core.
 *
 * `get`, `send`, `put`, `patch` and `remove` make a request below a repository or an owner, as the
 * core's own calls make them, and `accepting` asks for another media type; `bodyOf` writes a body
 * as the Rust crate does, and `sealed` sends one that holds what a file or a secret holds, shown by
 * its length alone; `githubAlone` refuses a call that GitHub alone takes on any other forge;
 * `numbered`, `segment`, `escaped` and `queried` put a number or a name into a path or a query as
 * the core does, `blank` tells a text of white space alone and `marked` a marker an HTML comment
 * may hold, and `fullSha` tells a commit's full id, which a write that names a head is held to;
 * `commentsAt` is where the comments on an issue or a pull request are listed, and `variablesAt`
 * and `variableAt` where a repository's CI variables are, as the core writes them.
 */

import { type HttpRequest, replacing } from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { type Members as SentMembers, bodyOf } from '../body.ts';
import type { Owner } from '../owner.ts';
import type { Repository } from '../repository.ts';

export { bodyOf, type Members as SentMembers, type Sent } from '../body.ts';
export { fullSha } from '../branch.ts';
export { sealed } from '../files.ts';
export { githubAlone } from '../forge.ts';
export { commentsAt } from '../keep.ts';
export { blank, escaped, marked, numbered, queried, segment } from '../names.ts';
export { variableAt, variablesAt } from '../variable.ts';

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

/** `request`, asking for the media type `media` alone in place of the forge's JSON. */
export function accepting(request: HttpRequest, media: string): HttpRequest {
    return replacing(request, 'Accept', SecretText.of(media));
}
