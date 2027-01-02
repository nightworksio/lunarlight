// Whether a URL is one a credential may be sent to.
//
// OAuth sends a client's secret, a code and a token to the URLs it names, and asks for TLS on every
// one (RFC 6749, sections 3.1 and 3.2; RFC 8414, section 2). So a URL here is `https`, or `http` to
// this machine's own loopback address alone, where a native app or a test listens (RFC 8252,
// section 7.3), and never one with a login in it. The rule is `lunarlight-http`'s base, read from
// the text the caller gave, byte by byte, so every language refuses the same URLs.
//
// A caller may allow `http` to any host, for a service that is reached over a network it trusts
// and serves no TLS, such as one on a private network beside it or one a test starts: what crosses
// it can then be read by whoever is on the way. Nothing else of the rule is lifted.

import { thrownAs } from '@nightworksio/lunarlight-shared';
import { Base, BaseError, type Plain } from '@nightworksio/lunarlight-http';

import { Failure } from './failure.ts';

/**
 * `url`, where a credential may be sent to it, over `http` to any host where `anywhere`, and with
 * no query where `pathOnly`, as an issuer has none. A URL refused is `bad_url`, with its fault and
 * the `endpoint` of a service's metadata it was read from, where it was read from one.
 */
export function secure(
    url: string,
    pathOnly: boolean,
    anywhere: boolean,
    endpoint?: string,
): string {
    based(url, pathOnly, anywhere ? 'allowed' : 'loopback', endpoint);
    return url;
}

/**
 * `url` as http's base, over plain `http` where `plain` allows, and refused as {@link secure}
 * refuses one: for what reads the parts of a URL a credential may be sent to.
 */
export function based(url: string, pathOnly: boolean, plain: Plain, endpoint?: string): Base {
    try {
        return pathOnly ? Base.new(url, plain) : Base.endpoint(url, plain);
    } catch (error) {
        // A URL is refused with a `BaseError`, and nothing else.
        const fault = thrownAs(error, BaseError).kind;
        throw new Failure('bad_url', endpoint === undefined ? { fault } : { fault, endpoint });
    }
}

/**
 * `url`, a URL {@link secure} took, parted after its host: its scheme and authority, and the path or
 * the query that follows them, where a well-known path is written between the two (RFC 8615).
 */
export function parted(url: string): readonly [string, string] {
    // A secure URL opens with its scheme and `://`.
    const host = url.indexOf('://') + 3;
    const ends = url.slice(host).search(/[/?]/);
    const at = ends === -1 ? url.length : host + ends;
    return [url.slice(0, at), url.slice(at)];
}

/** `base` with `pairs` added to its query, which it keeps. */
export function withQuery(base: string, pairs: string): string {
    const at = base.indexOf('?');
    let joint = '&';
    if (at === -1) {
        joint = '?';
    } else if (at + 1 === base.length) {
        joint = '';
    }
    return `${base}${joint}${pairs}`;
}
