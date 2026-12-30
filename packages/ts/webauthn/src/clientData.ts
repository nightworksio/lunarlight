// The client data: what the browser says of the ceremony it ran, which the authenticator signs the
// hash of.

import { MOST_CLIENT_DATA_BYTES } from './bounds.ts';
import { refuse } from './error.ts';
import { JsonObject } from './object.ts';
import type { Settings } from './settings.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/** The client data's `type` of a registration. */
export const CREATE = 'webauthn.create';

/** The client data's `type` of an authentication. */
export const GET = 'webauthn.get';

/**
 * Checks the client data `bytes` of a ceremony of `type` whose challenge was `challenge`, as Web
 * Authentication's sections 7.1 and 7.2 have a relying party check it: a JSON object whose `type`,
 * `challenge` and `origin` are text, with a truth value for `crossOrigin` and a text for
 * `topOrigin` where they are written; then the type, the challenge, the origin, and the frame the
 * ceremony ran in, in that order: one in a frame of another origin is taken where top origins are
 * configured and the browser names the page it ran on as one of them, or names none and the
 * relying party takes that (`unnamedTop`). Any other member is passed over, as a browser may add
 * one.
 */
export function checkClientData(
    settings: Settings,
    bytes: Uint8Array,
    type: string,
    challenge: Uint8Array,
): void {
    const members = JsonObject.read(bytes, MOST_CLIENT_DATA_BYTES, 'client_data');
    const written = members.text('type');
    const said = members.text('challenge');
    const origin = members.text('origin');
    const crossOrigin = members.value('crossOrigin') !== undefined && members.flag('crossOrigin');
    const topOrigin =
        members.value('topOrigin') === undefined ? undefined : members.text('topOrigin');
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
    // it may be framed in, and only from a browser that names the page it ran on, unless the
    // relying party takes one that does not: a browser before level 3 writes no `topOrigin`, and
    // its ceremony may have been framed by any page.
    if (crossOrigin && settings.topOrigins.length === 0) {
        refuse('cross_origin');
    }
    if (crossOrigin && topOrigin === undefined && settings.unnamedTop === 'refused') {
        refuse('top_origin');
    }
    if (topOrigin !== undefined && !settings.topOrigins.includes(topOrigin)) {
        refuse('top_origin');
    }
}
