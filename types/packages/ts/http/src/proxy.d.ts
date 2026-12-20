import { Address, type Range } from '../../ip/src/index.ts';
import type { Headers } from './retry.ts';
/**
 * The headers that belong to one connection, in lower case, which a proxy drops as it passes a
 * message on, whether or not `Connection` lists them: those RFC 9110 §7.6.1 names,
 * `Proxy-Connection` that older clients still send, the proxy's own credential and its challenge
 * (§11.7), and `Trailer`, whose fields a proxy that frames the body anew does not send.
 */
export declare const HOP_BY_HOP: readonly string[];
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
export declare function forwardedClient(peer: Address, headers: Headers, forwarding: Forwarding, trusted: readonly Range[]): Client;
/**
 * `headers` without those of one connection: each that {@link HOP_BY_HOP} names, and each that
 * `Connection` lists, whatever the case of its name.
 */
export declare function endToEnd(headers: Headers): Headers;
