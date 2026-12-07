// The media types and the names ActivityPub's documents are served and written with.

import { lower } from '@nightworksio/lunarlight-bytes';

import { trim } from './request.ts';

/** The media type an activity is sent as and a document is served and asked for as. */
export const ACTIVITY_JSON = 'application/activity+json';

/** The other media type a document is served as: JSON-LD under the Activity Streams profile. */
export const LD_JSON = 'application/ld+json; profile="https://www.w3.org/ns/activitystreams"';

/** The media type a WebFinger answer is served as (RFC 7033). */
export const JRD_JSON = 'application/jrd+json';

/** The Activity Streams context, which a document names as its `@context`, alone or among others. */
export const STREAMS = 'https://www.w3.org/ns/activitystreams';

/** The same context written over plain HTTP, which some servers write and every reader takes. */
export const STREAMS_HTTP = 'http://www.w3.org/ns/activitystreams';

/** Everyone, as an activity addresses them. */
export const PUBLIC = 'https://www.w3.org/ns/activitystreams#Public';

/**
 * Whether a document answered with the `Content-Type` `contentType` is an ActivityPub document:
 * `application/activity+json` with any parameters, or `application/ld+json` with a `profile` that
 * names the Activity Streams context among its URIs. The type is read in any case.
 *
 * A server answers a page meant for a browser at the same URL, and a page read as a document would
 * be read as whatever it happens to say.
 */
export function isActivityJson(contentType: string | undefined): boolean {
    if (contentType === undefined) {
        return false;
    }
    const at = contentType.indexOf(';');
    const kind = at < 0 ? contentType : contentType.slice(0, at);
    const parameters = at < 0 ? '' : contentType.slice(at + 1);
    switch (lower(trim(kind))) {
        case ACTIVITY_JSON:
            return true;
        case 'application/ld+json':
            return parameters.split(';').some((parameter) => {
                const profile = trim(parameter);
                return (
                    profile.startsWith('profile=') &&
                    profile
                        .slice('profile='.length)
                        .replace(/^"+|"+$/g, '')
                        .split(' ')
                        .includes(STREAMS)
                );
            });
        default:
            return false;
    }
}
