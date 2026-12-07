// The WebSocket addresses a session connects to, read as a WebSocket client reads them, and the
// host names it may connect under.

import { GatewayError } from './error.ts';

/** The most bytes of a host name, its root's dot left out (RFC 1035, section 2.3.4). */
const MOST_NAME = 253;

/** A label of a host name: letters, digits and hyphens, neither first nor last a hyphen. */
const LABEL = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/;

/** A last label a URL parser reads as a number: all digits, or `0x` and hexadecimal digits. */
const NUMERIC = /^(?:[0-9]*|0[xX][0-9a-fA-F]*)$/;

/**
 * `names`, each a host name as RFC 1123 writes one, in the form a host is compared in: in lower
 * case, without its root's dot. A `RangeError` names the first that is none.
 *
 * A name in another script is written in its ASCII form, its IDNA A-labels, as the Rust crate
 * `lunarlight-http` takes it.
 */
export function hostNames(names: readonly string[]): string[] {
    return names.map((name) => {
        const unrooted = name.endsWith('.') ? name.slice(0, -1) : name;
        const labels = unrooted.split('.');
        if (
            unrooted.length > MOST_NAME ||
            !labels.every((label) => LABEL.test(label)) ||
            NUMERIC.test(labels.at(-1) ?? '')
        ) {
            throw new RangeError(`${JSON.stringify(name)} is not a host name`);
        }
        return unrooted.toLowerCase();
    });
}

/** `text`, where it is a `wss` URL with a host and no login before it: `bad_url` otherwise. */
export function wss(text: string): URL {
    let url: URL;
    try {
        url = new URL(text);
    } catch {
        throw new GatewayError('bad_url');
    }
    if (
        url.protocol !== 'wss:' ||
        url.hostname === '' ||
        url.username !== '' ||
        url.password !== ''
    ) {
        throw new GatewayError('bad_url');
    }
    return url;
}

/** The query of `url`, empty where it ends with a bare `?`, and nothing where it has none. */
export function queryOf(url: URL): string | undefined {
    const before = url.href.split('#', 1)[0] ?? '';
    const mark = before.indexOf('?');
    return mark < 0 ? undefined : before.slice(mark + 1);
}

/** `url` with `query` as its query, or with none where it is nothing, as it is written. */
export function withQuery(url: URL, query: string | undefined): string {
    const copy = new URL(url.href);
    copy.search = query === undefined ? '' : `?${query}`;
    return copy.href;
}

/**
 * Whether `url` is on a host that is one of `domains`, each in the form a host is compared in, or
 * under one: a name, not an address, whose last labels are the domain's.
 *
 * A platform names where the next connection opens, and a session sends its token there. So a
 * frame that names a host elsewhere is not followed: the platform's own word is no proof that the
 * frame came from it.
 */
export function under(url: URL, domains: readonly string[]): boolean {
    const { hostname } = url;
    // A URL parser writes an IPv6 address in brackets, and reads a host whose last label is a
    // number as an IPv4 address, which it writes as four numbers.
    if (hostname.startsWith('[') || /^[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+$/.test(hostname)) {
        return false;
    }
    const host = hostname.replace(/\.+$/, '');
    return domains.some((domain) => {
        const name = domain.replace(/\.+$/, '');
        return host === name || host.endsWith(`.${name}`);
    });
}
