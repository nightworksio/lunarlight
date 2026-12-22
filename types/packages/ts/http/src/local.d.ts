import { Address } from '../../ip/src/index.ts';
import { HostName } from './host.ts';
import { type Headers } from './retry.ts';
/** What of a request named somewhere other than where a local API listens. */
export type NotHereKind = 'host' | 'origin';
/**
 * Why a request was refused by a local API's guard. It holds no header: the name a rebound request
 * carries is the attacker's, and is no one's to print.
 */
export declare class NotHere extends Error {
    readonly name = "NotHere";
    /** The kind's name, the same in every language. */
    readonly kind: NotHereKind;
    /** @internal */
    constructor(kind: NotHereKind);
}
/**
 * Where a local API listens: the port, whether it is served over TLS, whether it is offered past
 * this machine, and the names it answers to besides loopback's.
 *
 * On this machine alone it answers to loopback's names, `localhost` and any name under it (RFC 6761
 * §6.3), and to any loopback address; offered past this machine, to any address written as one too,
 * which cannot be made to resolve anywhere. Each name the caller gives besides is answered to on
 * either. A request with no `Origin` is let through: a script is entitled to say nothing of where it
 * is, and it is the browser this exists to catch, which always names it.
 */
export declare class Listening {
    #private;
    private constructor();
    /**
     * Listening on this machine and nowhere else, at `port`, over plain HTTP.
     *
     * @throws {RangeError} where `port` is no port of 16 bits
     */
    static here(port: number): Listening;
    /** Served over TLS, so that a `Host` naming no port names 443. */
    encrypted(): Listening;
    /** Offered past this machine, so that a host written as an address answers too. */
    beyond(): Listening;
    /** Answering to `name` too, compared without regard to case or the dot of the root. */
    named(name: HostName): Listening;
    /** The port it listens on. */
    port(): number;
    /**
     * Whether a request with `headers` says it came to where this listens, as the Rust crate's
     * `Listening::admits` holds it: one `Host`, naming a name it answers to at its port, and at
     * most one `Origin`, `http` or `https` and nothing but the scheme and the authority, naming the
     * same. A `Host` with no port names the port of the scheme this is served over, and an
     * `Origin` with none the port of its own scheme. `Origin: null` names nowhere.
     *
     * @throws {NotHere} `host` where the `Host` is missing, sent twice or names elsewhere, and
     *   `origin` where the `Origin` is sent twice, cannot be read or names elsewhere; the `Host` is
     *   read first
     */
    admits(headers: Headers): void;
}
/** `text` as an address, where it is one as it is written, and nothing where it is not. */
export declare function addressOf(text: string): Address | undefined;
