// The WebSocket addresses a session connects to, read as a WebSocket client reads them, and the
// host names it may connect under.

import { debugQuoted } from '@nightworksio/lunarlight-bytes';
import { HostName } from '@nightworksio/lunarlight-http';

import { GatewayError } from './error.ts';

/**
 * `names`, each a host name as RFC 1123 writes one, in the form a host is compared in: in lower
 * case, without its root's dot, as `lunarlight-http`'s `HostName` reads one. A `RangeError` names
 * the first that is none, quoted as the Rust crate quotes it.
 *
 * A name in another script is written in its ASCII form, its IDNA A-labels.
 */
export function hostNames(names: readonly string[]): string[] {
    return names.map((name) => {
        if (!HostName.is(name)) {
            throw new RangeError(`${debugQuoted(name)} is not a host name`);
        }
        return HostName.of(name).folded();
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
    const before = url.href.replace(/#[^]*/, '');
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
    if (hostname.startsWith('[') || /^\d+\.\d+\.\d+\.\d+$/.test(hostname)) {
        return false;
    }
    const host = undotted(hostname);
    return domains.some((domain) => {
        const name = undotted(domain);
        return host === name || host.endsWith(`.${name}`);
    });
}

/**
 * `name` without the dots at its end, read a character at a time from the end, where a pattern
 * anchored at the end would be tried again from every dot of a long run.
 */
function undotted(name: string): string {
    let end = name.length;
    while (name.charAt(end - 1) === '.') {
        end -= 1;
    }
    return name.slice(0, end);
}
