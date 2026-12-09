// The media types and the names ActivityPub's documents are served and written with.

import { type MediaReading, MediaType } from '@nightworksio/lunarlight-http';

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
 * names the Activity Streams context among its URIs. The type is read as the http package reads a
 * media type as `reading` says, in any case, and a field that is none is no document.
 *
 * A server answers a page meant for a browser at the same URL, and a page read as a document would
 * be read as whatever it happens to say.
 */
export function isActivityJson(
    contentType: string | undefined,
    reading: MediaReading = 'strict',
): boolean {
    const media = contentType === undefined ? undefined : MediaType.read(contentType, reading);
    switch (media?.essence()) {
        case ACTIVITY_JSON:
            return true;
        case 'application/ld+json': {
            // A profile is a list of URIs parted by spaces, and the context is one of them whole.
            const profiles = (media.parameter('profile') ?? '').split(' ');
            return profiles.some((profile) => profile === STREAMS);
        }
        default:
            return false;
    }
}
