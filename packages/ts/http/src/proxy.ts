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

import { lower, trimmed } from '@nightworksio/lunarlight-bytes';
import { Address, type Range } from '@nightworksio/lunarlight-ip';

import { hostAndPort } from './base.ts';
import { isToken, quotedAt, tokenAt } from './field.ts';
import { HostName } from './host.ts';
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
    let client = clientAt(peer.unmapped());
    if (!isTrusted(client.address)) {
        return client;
    }
    const wanted = lower(forwarding);
    const hops: (Client | undefined)[] = [];
    for (const [name, value] of headers) {
        if (lower(name) !== wanted) {
            continue;
        }
        if (forwarding === 'Forwarded') {
            forwarded(value, hops);
        } else {
            for (const entry of value.split(',')) {
                const kept = trimmed(entry, ' \t');
                if (kept !== '') {
                    const address = listed(kept);
                    hops.push(address === undefined ? undefined : clientAt(address));
                }
            }
        }
    }
    for (const hop of hops.reverse()) {
        if (hop === undefined) {
            break;
        }
        client = hop;
        if (!isTrusted(hop.address)) {
            break;
        }
    }
    return client;
}

/**
 * `headers` without those of one connection: each that {@link HOP_BY_HOP} names, and each that
 * `Connection` lists, whatever the case of its name.
 */
export function endToEnd(headers: Headers): Headers {
    const dropped = new Set(HOP_BY_HOP);
    for (const [name, value] of headers) {
        if (lower(name) === 'connection') {
            for (const listed of value.split(',')) {
                const token = lower(trimmed(listed, ' \t'));
                if (isToken(token)) {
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

/**
 * The client the `Forwarded` element at `start` of `field` names, and where it ends, where it can
 * be read and names an address.
 */
function element(field: string, start: number): readonly [Client, number] | undefined {
    const named = new Set<string>();
    let node: string | undefined;
    let proto: string | undefined;
    let host: string | undefined;
    let at = start;
    for (;;) {
        // A pair may be empty: `;` follows `;`, or ends the element.
        const next = field[at];
        if (!(
            next === undefined ||
            next === ';' ||
            next === ',' ||
            next === ' ' ||
            next === '\t'
        )) {
            const token = tokenAt(field, at);
            if (token === undefined || field[token[1]] !== '=') {
                return undefined;
            }
            const name = lower(token[0]);
            const value =
                field[token[1] + 1] === '"'
                    ? quotedAt(field, token[1] + 2)
                    : tokenAt(field, token[1] + 1);
            if (value === undefined || named.has(name)) {
                return undefined;
            }
            if (name === 'for') {
                node = value[0];
            } else if (name === 'proto') {
                proto = scheme(value[0]);
                if (proto === undefined) {
                    return undefined;
                }
            } else if (name === 'host') {
                host = authority(value[0]);
                if (host === undefined) {
                    return undefined;
                }
            }
            named.add(name);
            at = value[1];
        }
        if (field[at] !== ';') {
            break;
        }
        at += 1;
    }
    const address = node === undefined ? undefined : nodeAddress(node, true);
    return address === undefined ? undefined : [{ address, proto, host }, at];
}

/**
 * Where the element at `start` of `field` ends: at the next comma that is not in a quoted string,
 * or at the end.
 */
function pastElement(field: string, start: number): number {
    let quoted = false;
    for (let at = start; at < field.length; at += 1) {
        const character = field[at];
        if (character === '\\' && quoted) {
            at += 1;
        } else if (character === '"') {
            quoted = !quoted;
        } else if (character === ',' && !quoted) {
            return at;
        }
    }
    return field.length;
}

/** `text` as an address, where it is one as it is written, and nothing where it is not. */
function addressOf(text: string): Address | undefined {
    try {
        return Address.read(text);
    } catch {
        return undefined;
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
        const close = text.indexOf(']');
        if (close < 0) {
            return undefined;
        }
        inner = text.slice(1, close);
        after = text.slice(close + 1);
        family = 6;
    } else {
        const colon = text.indexOf(':');
        const end = colon < 0 ? text.length : colon;
        inner = text.slice(0, end);
        after = text.slice(end);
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
        : /^[0-9]{1,5}$/.test(port);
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
    const read =
        host.startsWith('[') && host.endsWith(']')
            ? addressOf(host.slice(1, -1))?.version() === 6
            : addressOf(host) !== undefined || nameOf(host);
    return read ? text : undefined;
}

/** Whether `text` is a host name. */
function nameOf(text: string): boolean {
    try {
        HostName.of(text);
        return true;
    } catch {
        return false;
    }
}
