// What the proxies in front of a server say of the requests they pass on, and the headers that
// belong to one connection and no further, as the Rust crate's `proxy` module reads them.
//
// A server behind a proxy is connected to by the proxy, so the address it sees is the proxy's, and
// the client's is in a header the proxy writes: `Forwarded` (RFC 7239) or `X-Forwarded-For`, which
// no RFC defines and every proxy writes. Each proxy appends the address it was connected from, and
// anyone may write whatever they like into the list before it reaches the first proxy. So the list
// is believed from the right, one hop at a time, and only so far as the proxies a caller trusts
// wrote it. A caller names the one header its proxies write: reading both lets a client write the
// one the proxies leave alone.

import { cut, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { Address, type Range } from '@nightworksio/lunarlight-ip';

import { hostAndPort } from './base.ts';
import { isToken, quotedAt, tokenAt } from './field.ts';
import { HostName } from './host.ts';
import { addressOf } from './local.ts';
import type { Headers } from './retry.ts';

/**
 * The headers that belong to one connection, in lower case, which a proxy drops as it passes a
 * message on, whether or not `Connection` lists them: those RFC 9110 §7.6.1 names,
 * `Proxy-Connection` that older clients still send, the proxy's own credential and its challenge
 * (§11.7), and `Trailer`, whose fields a proxy that frames the body anew does not send.
 */
export const HOP_BY_HOP: readonly string[] = [
    'connection',
    'keep-alive',
    'proxy-authenticate',
    'proxy-authorization',
    'proxy-connection',
    'te',
    'trailer',
    'transfer-encoding',
    'upgrade',
];

/**
 * The headers a proxy passes on whatever a `Connection` lists, in lower case: those the server
 * behind it decides by. A client may list any name in its `Connection`, so a proxy that dropped each
 * would strip, at the client's word, what the server reads of who asks (`Authorization`, `Cookie`),
 * of who the client is (`Forwarded` and the `X-Forwarded-` headers, `X-Real-IP`), or of what the
 * message is (`Host` and the `Content-` headers that frame and read its body). None of them belongs
 * to one connection, and {@link HOP_BY_HOP} names none of them.
 */
export const END_TO_END: readonly string[] = [
    'authorization',
    'content-encoding',
    'content-length',
    'content-type',
    'cookie',
    'forwarded',
    'host',
    'x-forwarded-for',
    'x-forwarded-host',
    'x-forwarded-proto',
    'x-real-ip',
];

/** The header a caller's proxies name each client in. */
export type Forwarding = 'Forwarded' | 'X-Forwarded-For';

/** The client a request came from, as far as the proxies a caller trusts tell it. */
export interface Client {
    /** The client's address, an IPv4-mapped one as the IPv4 address it maps. */
    readonly address: Address;
    /** The scheme the client asked with, in lower case, where a `Forwarded` element says so. */
    readonly proto: string | undefined;
    /** The `Host` the client asked for, as a `Forwarded` element wrote it. */
    readonly host: string | undefined;
}

/** The client at `address`, of whom nothing else is said. */
function clientAt(address: Address): Client {
    return { address, proto: undefined, host: undefined };
}

/**
 * The client of a request that connected from `peer` with `headers`, as the proxies in `trusted`
 * tell it in the header `forwarding` names, as the Rust crate's `proxy::client` reads it.
 *
 * Where `peer` is no proxy the caller trusts, it is the client, and nothing a header says is read.
 * Otherwise the header's list is read from the right: each address that a trusted proxy names is
 * the hop before it, and the first that is not trusted is the client. Where the list runs out, the
 * leftmost address is the client. Where an entry cannot be read, or names no address (`unknown`,
 * an obfuscated node of RFC 7239 §6.3, or a `Forwarded` element with no `for`), the walk stops at
 * the last address it read. Every header of the name, in the order received, is one list, and an
 * empty entry is passed over.
 *
 * A `Forwarded` element is read as RFC 7239 §4 writes one: `;`-parted pairs, each name a token,
 * each value a token or a quoted string, no name twice, a `for` of an IPv4 address or a bracketed
 * IPv6 one with an optional port, a `proto` that is a URI scheme and a `host` that is a `Host`.
 */
export function forwardedClient(
    peer: Address,
    headers: Headers,
    forwarding: Forwarding,
    trusted: readonly Range[],
): Client {
    const isTrusted = (address: Address) => trusted.some((range) => range.contains(address));
    const client = clientAt(peer.unmapped());
    if (!isTrusted(client.address)) {
        return client;
    }
    return walked(client, hopsIn(headers, forwarding).reverse(), isTrusted);
}

/**
 * The hops every header `forwarding` names lists, in the order they were received, each a client or
 * `undefined` where its entry names none.
 */
function hopsIn(headers: Headers, forwarding: Forwarding): (Client | undefined)[] {
    const wanted = lower(forwarding);
    const hops: (Client | undefined)[] = [];
    for (const [name, value] of headers) {
        if (lower(name) !== wanted) {
            continue;
        }
        if (forwarding === 'Forwarded') {
            forwarded(value, hops);
        } else {
            forwardedFor(value, hops);
        }
    }
    return hops;
}

/**
 * The client the trusted proxy `client` was connected from, as `hops`, nearest first, tell it: each
 * hop a trusted proxy names is believed, and the walk stops at the first that is not trusted, which
 * is the client, or at a hop that names no address, leaving the last that did.
 */
function walked(
    client: Client,
    hops: readonly (Client | undefined)[],
    isTrusted: (address: Address) => boolean,
): Client {
    let told = client;
    for (const hop of hops) {
        if (hop === undefined) {
            break;
        }
        told = hop;
        if (!isTrusted(hop.address)) {
            break;
        }
    }
    return told;
}

/**
 * The hops of an `X-Forwarded-For` field, each the client its entry names or `undefined` where it
 * names none, appended to `hops`. An empty entry is passed over.
 */
function forwardedFor(field: string, hops: (Client | undefined)[]): void {
    for (const entry of field.split(',')) {
        const kept = trimmed(entry, ' \t');
        if (kept !== '') {
            const address = listed(kept);
            hops.push(address === undefined ? undefined : clientAt(address));
        }
    }
}

/**
 * `headers` without those of one connection: each that {@link HOP_BY_HOP} names, and each that
 * `Connection` lists but {@link END_TO_END} does not, whatever the case of its name. A proxy that
 * writes headers of its own, such as `X-Forwarded-For`, writes them after this, onto what it answers.
 */
export function endToEnd(headers: Headers): Headers {
    const dropped = new Set(HOP_BY_HOP);
    for (const [name, value] of headers) {
        if (lower(name) === 'connection') {
            for (const listed of value.split(',')) {
                const token = lower(trimmed(listed, ' \t'));
                if (isToken(token) && !END_TO_END.includes(token)) {
                    dropped.add(token);
                }
            }
        }
    }
    return headers.filter(([name]) => !dropped.has(lower(name)));
}

/**
 * The hops of a `Forwarded` field, each a client or `undefined` where its element cannot be read or
 * names no address, appended to `hops`. An element that cannot be read is passed over to the next
 * comma outside a quoted string, so the elements after it are read as they were written.
 */
function forwarded(field: string, hops: (Client | undefined)[]): void {
    let at = 0;
    for (;;) {
        at = past(field, at);
        if (at >= field.length) {
            return;
        }
        if (field[at] === ',') {
            at += 1;
            continue;
        }
        const read = element(field, at);
        const end = read === undefined ? at : past(field, read[1]);
        if (read !== undefined && (end >= field.length || field[end] === ',')) {
            hops.push(read[0]);
            at = end;
        } else {
            hops.push(undefined);
            at = pastElement(field, at);
        }
    }
}

/** Where the spaces and tabs from `at` of `field` end. */
function past(field: string, at: number): number {
    let end = at;
    while (field[end] === ' ' || field[end] === '\t') {
        end += 1;
    }
    return end;
}

/** What the pairs of a `Forwarded` element say: the node it is `for`, and the scheme and host. */
interface Said {
    node: string | undefined;
    proto: string | undefined;
    host: string | undefined;
}

/**
 * The client the `Forwarded` element at `start` of `field` names, and where it ends, where it can
 * be read and names an address.
 */
function element(field: string, start: number): readonly [Client, number] | undefined {
    const named = new Set<string>();
    const said: Said = { node: undefined, proto: undefined, host: undefined };
    let at = start;
    for (;;) {
        // A pair may be empty: `;` follows `;`, or ends the element.
        if (!endsPair(field[at])) {
            const pair = pairAt(field, at);
            if (pair === undefined || named.has(pair[0]) || !heard(said, pair[0], pair[1])) {
                return undefined;
            }
            named.add(pair[0]);
            at = pair[2];
        }
        if (field[at] !== ';') {
            break;
        }
        at += 1;
    }
    const address = said.node === undefined ? undefined : nodeAddress(said.node, true);
    return address === undefined
        ? undefined
        : [{ address, proto: said.proto, host: said.host }, at];
}

/** Whether `next`, the character a pair would start at, ends the pair or the element instead. */
function endsPair(next: string | undefined): boolean {
    return next === undefined || next === ';' || next === ',' || next === ' ' || next === '\t';
}

/**
 * The pair at `at` of `field`, its name in lower case, its value, a token or a quoted string, and
 * where it ends, where it is written as RFC 7239 writes one.
 */
function pairAt(field: string, at: number): readonly [string, string, number] | undefined {
    const token = tokenAt(field, at);
    if (token === undefined || field[token[1]] !== '=') {
        return undefined;
    }
    const value =
        field[token[1] + 1] === '"' ? quotedAt(field, token[1] + 2) : tokenAt(field, token[1] + 1);
    return value === undefined ? undefined : [lower(token[0]), value[0], value[1]];
}

/**
 * Takes the pair `name` and `value` into `said`, and answers whether it holds: a `proto` that is
 * no scheme and a `host` that is no `Host` do not. A pair of another name says nothing read here.
 */
function heard(said: Said, name: string, value: string): boolean {
    switch (name) {
        case 'for':
            said.node = value;
            return true;
        case 'proto':
            said.proto = scheme(value);
            return said.proto !== undefined;
        case 'host':
            said.host = authority(value);
            return said.host !== undefined;
        default:
            return true;
    }
}

/**
 * Where the element at `start` of `field` ends: at the next comma that is not in a quoted string,
 * or at the end.
 */
function pastElement(field: string, start: number): number {
    let quoted = false;
    for (let at = start; ; at += 1) {
        const character = field[at];
        if (character === undefined) {
            return field.length;
        }
        if (character === '\\' && quoted) {
            at += 1;
        } else if (character === '"') {
            quoted = !quoted;
        } else if (character === ',' && !quoted) {
            return at;
        }
    }
}

/**
 * The address an entry of `X-Forwarded-For` names: an address as it is written, an IPv4 one with a
 * port, or a bracketed IPv6 one with or without a port.
 */
function listed(entry: string): Address | undefined {
    return addressOf(entry)?.unmapped() ?? nodeAddress(entry, false);
}

/**
 * The address a node names (RFC 7239 §6): an IPv4 address or a bracketed IPv6 one, and a port
 * after a `:` where there is one, an obfuscated one (`_` and letters, digits, `.`, `_` and `-`)
 * only where `obfuscated` says. `unknown` and an obfuscated name name none.
 */
function nodeAddress(text: string, obfuscated: boolean): Address | undefined {
    let inner: string;
    let after: string;
    let family: 4 | 6;
    if (text.startsWith('[')) {
        const parts = cut(text.slice(1), ']');
        if (parts === undefined) {
            return undefined;
        }
        [inner, after] = parts;
        family = 6;
    } else {
        // An IPv4 address runs to the `:` of its port, or to the end.
        [inner] = text.split(':') as [string, ...string[]];
        after = text.slice(inner.length);
        family = 4;
    }
    const address = addressOf(inner);
    if (address?.version() !== family || !ported(after, obfuscated)) {
        return undefined;
    }
    return address.unmapped();
}

/**
 * Whether `after`, what follows a node's address, is nothing or a `:` and a port: one to five
 * digits, or an obfuscated one where `obfuscated` says.
 */
function ported(after: string, obfuscated: boolean): boolean {
    if (!after.startsWith(':')) {
        return after === '';
    }
    const port = after.slice(1);
    return port.startsWith('_')
        ? obfuscated && /^_[A-Za-z0-9._-]+$/.test(port)
        : /^\d{1,5}$/.test(port);
}

/** `text` as a URI scheme (RFC 3986 §3.1), in lower case. */
function scheme(text: string): string | undefined {
    return /^[A-Za-z][A-Za-z0-9+.-]*$/.test(text) ? lower(text) : undefined;
}

/** `text` where it is a `Host`: a host name, an IPv4 address or a bracketed IPv6 one, and a port. */
function authority(text: string): string | undefined {
    let host: string;
    try {
        [host] = hostAndPort(text);
    } catch {
        return undefined;
    }
    // A host that opens with `[` is read to its `]`, which ends it.
    const read = host.startsWith('[')
        ? addressOf(host.slice(1, -1))?.version() === 6
        : addressOf(host) !== undefined || HostName.is(host);
    return read ? text : undefined;
}
