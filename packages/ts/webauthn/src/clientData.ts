// The client data: what the browser says of the ceremony it ran, which the authenticator signs the
// hash of.

import { jsonObject } from '@nightworksio/lunarlight-bytes';
import { base64url } from '@nightworksio/lunarlight-crypto';

import { MOST_CLIENT_DATA_BYTES } from './bounds.ts';
import { refuse } from './error.ts';
import type { Settings } from './settings.ts';

/** The client data's `type` of a registration. */
export const CREATE = 'webauthn.create';

/** The client data's `type` of an authentication. */
export const GET = 'webauthn.get';

/**
 * Checks the client data `bytes` of a ceremony of `type` whose challenge was `challenge`, as Web
 * Authentication's sections 7.1 and 7.2 have a relying party check it: a JSON object whose `type`,
 * `challenge` and `origin` are text, with a truth value for `crossOrigin` and a text for
 * `topOrigin` where they are written; then the type, the challenge, the origin, and the frame the
 * ceremony ran in, in that order. Any other member is passed over, as a browser may add one.
 */
export function checkClientData(
    settings: Settings,
    bytes: Uint8Array,
    type: string,
    challenge: Uint8Array,
): void {
    const members = bytes.length > MOST_CLIENT_DATA_BYTES ? undefined : jsonObject(bytes);
    const written = members?.['type'];
    const said = members?.['challenge'];
    const origin = members?.['origin'];
    const crossOrigin = members?.['crossOrigin'];
    const topOrigin = members?.['topOrigin'];
    if (
        typeof written !== 'string' ||
        typeof said !== 'string' ||
        typeof origin !== 'string' ||
        (crossOrigin !== undefined && typeof crossOrigin !== 'boolean') ||
        (topOrigin !== undefined && typeof topOrigin !== 'string')
    ) {
        return refuse('client_data');
    }
    if (written !== type) {
        refuse('type');
    }
    if (said !== base64url(challenge)) {
        refuse('challenge');
    }
    if (!settings.origins.includes(origin)) {
        refuse('origin');
    }
    // A ceremony in a frame of another origin is taken only by a relying party that names the pages
    // it may be framed in; the page is checked where the browser names it, which an older one does
    // not.
    if (crossOrigin === true && settings.topOrigins.length === 0) {
        refuse('cross_origin');
    }
    if (topOrigin !== undefined && !settings.topOrigins.includes(topOrigin)) {
        refuse('top_origin');
    }
}
