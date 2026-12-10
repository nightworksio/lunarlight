// The forms a relying party's id and its origins are written in.
//
// A browser writes the origin of the page a ceremony ran on into the client data, and the relying
// party compares it with the origins it configured, byte for byte. An origin configured in a form
// no browser writes, such as with the port 443 or a path, is one no ceremony ever matches, so it is
// refused when the relying party is built.

import { fromBase64url } from '@nightworksio/lunarlight-crypto';

/** The most bytes of a domain name. */
const MOST_DOMAIN_BYTES = 253;

/** One label of a domain name: lower-case letters, digits and hyphens, not at either end. */
const LABEL = /^(?!-)[a-z0-9-]{1,63}(?<!-)$/u;

/** What an Android app's origin starts with: the SHA-256 of its signing certificate follows. */
const ANDROID = 'android:apk-key-hash:';

/**
 * Whether `text` is a domain name as a relying party's id is one: labels of lower-case letters,
 * digits and hyphens, none empty, none starting or ending with a hyphen, and the last not all
 * digits, which would make it an IPv4 address.
 */
export function isDomain(text: string): boolean {
    const labels = text.split('.');
    return (
        text.length <= MOST_DOMAIN_BYTES &&
        !/^[0-9]*$/u.test(labels.at(-1) ?? '') &&
        labels.every((label) => LABEL.test(label))
    );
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
    const scheme = /^(https?):\/\/([^:]*)(?::([^]*))?$/u.exec(text);
    if (scheme === null) {
        return false;
    }
    const [, name = '', host = '', port] = scheme;
    const local = name === 'http';
    const ported =
        port === undefined ||
        (port !== (local ? '80' : '443') &&
            /^[1-9][0-9]{0,4}$/u.test(port) &&
            Number(port) <= 65535);
    return (
        ported && isDomain(host) && (!local || host === 'localhost' || host.endsWith('.localhost'))
    );
}
