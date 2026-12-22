// The requests the core and its families of calls make below a repository or an owner, written
// once: a read, and a post of JSON.

import type { HttpRequest } from '@nightworksio/lunarlight-http';

import { type Members, bodyOf } from './body.ts';
import type { Owner } from './owner.ts';
import type { Repository } from './repository.ts';

/** Where a request is made below: a repository, or an owner. */
export type Below = Repository | Owner;

/** A request reading `tail` below `below`, as the core's own reads are made. */
export function get(below: Below, tail: string): HttpRequest {
    return below.api().request('GET', below.url() + tail);
}

/** A request posting `sent` as JSON to `tail` below `below`. */
export function send(below: Below, tail: string, sent: Members): HttpRequest {
    return below.api().request('POST', below.url() + tail, bodyOf(sent));
}
