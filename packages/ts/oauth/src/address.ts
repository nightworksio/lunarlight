// Whether a URL is one a credential may be sent to.
//
// OAuth sends a client's secret, a code and a token to the URLs it names, and asks for TLS on every
// one (RFC 6749, sections 3.1 and 3.2; RFC 8414, section 2). So a URL here is `https`, or `http` to
// this machine's own loopback address alone, where a native app or a test listens (RFC 8252,
// section 7.3), and never one with a login in it. The rule is read from the text the caller gave,
// byte by byte, so every language refuses the same URLs.
//
// A caller may allow `http` to any host, for a service that is reached over a network it trusts
// and serves no TLS, such as one on a private network beside it or one a test starts: what crosses
// it can then be read by whoever is on the way. Nothing else of the rule is lifted.

import { lower } from '@nightworksio/lunarlight-bytes';

import { Failure } from './failure.ts';

/** The hosts `http` may be used for: this machine's own. */
const LOOPBACK = ['localhost', '127.0.0.1', '[::1]'];

/**
 * `url`, where a credential may be sent to it, over `http` to any host where `anywhere`, and with
 * no query where `pathOnly`, as an issuer has none.
 */
export function secure(url: string, pathOnly: boolean, anywhere: boolean): string {
    const refused = new Failure('bad_url');
    if (!/^[\x21-\x7e]*$/.test(url) || url.includes('#') || (pathOnly && url.includes('?'))) {
        throw refused;
    }
    const plain = url.startsWith('http://');
    if (!plain && !url.startsWith('https://')) {
        throw refused;
    }
    const rest = url.slice(plain ? 7 : 8);
    const authority = rest.split(/[/?]/, 1)[0] ?? '';
    const named = authority.includes('@') ? undefined : host(authority);
    if (named === undefined || (plain && !anywhere && !LOOPBACK.includes(lower(named)))) {
        throw refused;
    }
    return url;
}

/** `base` with `pairs` added to its query, which it keeps. */
export function withQuery(base: string, pairs: string): string {
    const at = base.indexOf('?');
    const joint = at < 0 ? '?' : at + 1 === base.length ? '' : '&';
    return `${base}${joint}${pairs}`;
}

/** The host of `authority`, without its port, where it has one and any port is digits. */
function host(authority: string): string | undefined {
    let named: string;
    let port: string | undefined;
    if (authority.startsWith('[')) {
        const end = authority.indexOf(']');
        if (end < 0) {
            return undefined;
        }
        named = authority.slice(0, end + 1);
        const after = authority.slice(end + 1);
        if (after !== '' && !after.startsWith(':')) {
            return undefined;
        }
        port = after === '' ? undefined : after.slice(1);
    } else {
        const at = authority.indexOf(':');
        named = at < 0 ? authority : authority.slice(0, at);
        port = at < 0 ? undefined : authority.slice(at + 1);
    }
    const digits = port === undefined || /^[0-9]+$/.test(port);
    return named !== '' && named !== '[]' && digits ? named : undefined;
}
