// A document fetched by its id, as a request, and the server's answer read.
//
// The request reaches whatever host the id names, which a stranger chose, so send it through a
// client that reaches only public addresses.

import {
    type HttpRequest,
    type HttpResponse,
    headerOf,
    succeeded,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { refused, ActivityPubError } from './error.ts';
import { documentOf } from './id.ts';
import { ACTIVITY_JSON, isActivityJson } from './media.ts';
import { type Rules, bytesOf, rules } from './read.ts';

/**
 * The request for the document `id` names: a `GET` of the id without its fragment, asking for
 * ActivityPub JSON, saying it is sent by `agent`, and reading no more of the answer than `rules`
 * read of a document.
 */
export function fetch(id: string, rules: Rules, agent: string): HttpRequest {
    if (rules.ids.origin(id) === undefined) {
        throw refused('bad_id');
    }
    return {
        method: 'GET',
        url: SecretText.of(documentOf(id)),
        headers: [
            ['Accept', SecretText.of(ACTIVITY_JSON)],
            ['User-Agent', SecretText.of(agent)],
        ],
        body: undefined,
        mostBytes: rules.limits.mostBytes(),
    };
}

/**
 * The body of `response`, the answer to a {@link fetch}, where it is a document: its media type is
 * read as `given` says, strictly unless a caller asks otherwise.
 */
export function answered(response: HttpResponse, given: Rules = rules()): Uint8Array {
    if (!succeeded(response)) {
        throw new ActivityPubError('status', response.status);
    }
    if (!isActivityJson(headerOf(response, 'content-type'), given.media)) {
        throw refused('not_activity_json');
    }
    if (response.body === null) {
        throw refused('too_large');
    }
    return bytesOf(response.body);
}
