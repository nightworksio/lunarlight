// The forms a relying party's id and its origins are written in.
//
// A browser writes the origin of the page a ceremony ran on into the client data, and the relying
// party compares it with the origins it configured, byte for byte. An origin configured in a form
// no browser writes, such as with the port 443 or a path, is one no ceremony ever matches, so it is
// refused when the relying party is built.

import { isHostName } from '@nightworksio/lunarlight-shared';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

/**
 * An origin of the web: its scheme, its host, and its port where one is written, which takes all
 * that follows the host's colon, so that a match reaches the end.
 */
const ORIGIN = /^(https?):\/\/([^:]*)(?::([^]*))?/u;

/** What an Android app's origin starts with: the SHA-256 of its signing certificate follows. */
const ANDROID = 'android:apk-key-hash:';

/**
 * Whether `text` is a domain name as a relying party's id is one: a host name by the grammar every
 * package holds one to, with no root's dot, in lower case. A browser writes a page's host in lower
 * case, so an id with a capital matches no ceremony; and a name whose last label is a number, such
 * as `127.0.0.1` or `api.0x7f`, is read by a browser as an address, which no relying party's id is.
 */
export function isDomain(text: string): boolean {
    return !/[A-Z]/u.test(text) && isHostName(text);
}

/**
 * Whether `text` is an origin as a browser writes one: `https://` and a domain, `http://` and
 * `localhost` or a name under it, each with a port where it is not the scheme's own; and, where
 * `apps` is, an Android app's origin.
 */
export function isOrigin(text: string, apps: boolean): boolean {
    if (text.startsWith(ANDROID)) {
        return apps && fromBase64url(text.slice(ANDROID.length))?.length === 32;
    }
    const found = ORIGIN.exec(text);
    const host = found?.[2];
    if (host === undefined) {
        return false;
    }
    const local = found?.[1] === 'http';
    const port = found?.[3];
    const ported = port === undefined || (port !== (local ? '80' : '443') && isPort(port));
    return (
        ported && isDomain(host) && (!local || host === 'localhost' || host.endsWith('.localhost'))
    );
}

/** Whether `text` is a port as a browser writes one: 1 to 65535, in digits, no zero first. */
function isPort(text: string): boolean {
    const number = Number.parseInt(text, 10);
    return String(number) === text && number > 0 && number <= 65535;
}
