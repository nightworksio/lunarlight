// A guard for an API that listens on this machine, against a page that rebinds a name to it, as the
// Rust crate's `local` module holds a request to where it listens.
//
// An API on loopback is reachable from any page its user happens to visit. Such a page cannot read
// a response from another origin, but it can send a request the API acts on, and a check of the
// `Origin` alone is defeated by DNS rebinding: the page's own name is made to resolve to
// `127.0.0.1`, so its requests reach the API as requests to the page's own origin, carrying that
// name in their `Host`. What a rebinding needs is a name, as a name is what it rebinds, so a request
// is held to the names the API answers to: its `Host`, and its `Origin` where it has one, each at
// the port the API listens on.

import { cut, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { Address } from '@nightworksio/lunarlight-ip';

import { agreed, hostAndPort } from './base.ts';
import { HostName } from './host.ts';
import { type Headers, headerValues } from './retry.ts';

/** The port a `Host` or an `Origin` with none names over plain HTTP. */
const HTTP_PORT = 80;

/** The port a `Host` or an `Origin` with none names over HTTPS. */
const HTTPS_PORT = 443;

/** The port an `Origin` of each scheme read names where it names none. */
const SCHEME_PORTS: ReadonlyMap<string, number> = new Map([
    ['http', HTTP_PORT],
    ['https', HTTPS_PORT],
]);

/** What of a request named somewhere other than where a local API listens. */
export type NotHereKind = 'host' | 'origin';

const SAYS: Readonly<Record<NotHereKind, string>> = {
    host: "the request's Host names no host this listens as, at its port",
    origin: "the request's Origin, or its Sec-Fetch-Site, names no origin this listens at",
};

/**
 * Why a request was refused by a local API's guard. It holds no header: the name a rebound request
 * carries is the attacker's, and is no one's to print.
 */
export class NotHere extends Error {
    override readonly name = 'NotHere';
    /** The kind's name, the same in every language. */
    readonly kind: NotHereKind;

    /** @internal */
    constructor(kind: NotHereKind) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/** The addresses a strict API answers to, as they are written. */
const STRICT: readonly string[] = ['127.0.0.1', '[::1]'];

/** What a {@link Listening} holds. */
interface Place {
    readonly port: number;
    readonly encrypted: boolean;
    readonly beyond: boolean;
    readonly strict: boolean;
    readonly names: readonly HostName[];
}

/**
 * Where a local API listens: the port, whether it is served over TLS, whether it is offered past
 * this machine, the names it answers to besides loopback's, and how strictly it reads an address and
 * its port.
 *
 * On this machine alone it answers to loopback's names, `localhost` and any name under it (RFC 6761
 * §6.3), and to any loopback address; offered past this machine, to any address written as one too,
 * which cannot be made to resolve anywhere. Each name the caller gives besides is answered to on
 * either.
 *
 * A browser sends no `Origin` with a `GET` it navigates to or loads an image by, so a page of another
 * site reaches the API through those. Such a request carries `Sec-Fetch-Site` (Fetch Metadata), and
 * one that says `cross-site` is refused. A request with neither header is let through: a script is
 * entitled to say nothing of where it is, and it is the browser this exists to catch, and a browser
 * that names neither is one too old to send either.
 */
export class Listening {
    readonly #place: Place;

    private constructor(place: Place) {
        this.#place = place;
    }

    /** The same, but for what `changed` says. */
    #with(changed: Partial<Place>): Listening {
        return new Listening({ ...this.#place, ...changed });
    }

    /**
     * Listening on this machine and nowhere else, at `port`, over plain HTTP.
     *
     * @throws {RangeError} where `port` is no port of 16 bits
     */
    static here(port: number): Listening {
        if (!Number.isInteger(port) || port < 0 || port > 0xffff) {
            throw new RangeError(`${port} is no port`);
        }
        return new Listening({ port, encrypted: false, beyond: false, strict: false, names: [] });
    }

    /** Served over TLS, so that a `Host` naming no port names 443. */
    encrypted(): Listening {
        return this.#with({ encrypted: true });
    }

    /** Offered past this machine, so that a host written as an address answers too. */
    beyond(): Listening {
        return this.#with({ beyond: true });
    }

    /**
     * Answering to `127.0.0.1` and `[::1]` alone of the loopback addresses, each as it is written here:
     * not to another of them, nor to another spelling of these two. And a `Host` or an `Origin` that
     * names no port is refused, whatever its scheme's is.
     *
     * `localhost` and a name under it answer still, with the port, as people type them: both stay on
     * this machine (RFC 6761 §6.3). A name that only resolves to loopback is refused, as it always is.
     *
     * A browser leaves the port out where it is its scheme's, 80 or 443, so one reaches an API held
     * strictly at another port alone. What {@link beyond} and {@link named} add answers still, with
     * its port.
     */
    strictly(): Listening {
        return this.#with({ strict: true });
    }

    /** Answering to `name` too, compared without regard to case or the dot of the root. */
    named(name: HostName): Listening {
        return this.#with({ names: [...this.#place.names, name] });
    }

    /** The port it listens on. */
    port(): number {
        return this.#place.port;
    }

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
    admits(headers: Headers): void {
        this.admitsHost(headers);
        this.admitsOrigin(headers);
    }

    /**
     * Whether the one `Host` of `headers` names a name this answers to at its port, whatever the
     * `Origin` says: for a service that lets pages of other origins ask it, as its own CORS says,
     * and has still to refuse a name rebound to it.
     *
     * @throws {NotHere} `host` where the `Host` is missing, sent twice or names elsewhere
     */
    admitsHost(headers: Headers): void {
        const hosts = headerValues(headers, 'host');
        const [host] = hosts;
        const fallback = this.#place.encrypted ? HTTPS_PORT : HTTP_PORT;
        if (host === undefined || hosts.length > 1 || !this.#answers(host, fallback)) {
            throw new NotHere('host');
        }
    }

    /**
     * Whether the `Origin` of `headers`, where it has one, names an origin this listens at, whatever
     * the `Host` says: for a server behind a proxy that writes the `Host` itself. On its own it
     * stops no name rebound to this machine, whose pages name themselves in both, so what stands
     * before the server has to hold the `Host`.
     *
     * A request with no `Origin` is held to its `Sec-Fetch-Site`, where it has one: a browser that
     * sends it for a navigation or an image of a page of another site says `cross-site`. A request
     * with neither is let through.
     *
     * @throws {NotHere} `origin` where the `Origin` is sent twice, cannot be read or names elsewhere,
     *   or where there is none and a `Sec-Fetch-Site` says `cross-site`
     */
    admitsOrigin(headers: Headers): void {
        const origins = headerValues(headers, 'origin');
        const [origin] = origins;
        const refused =
            origin === undefined
                ? headerValues(headers, 'sec-fetch-site').some(isCrossSite)
                : origins.length > 1 || !this.#answersOrigin(origin);
        if (refused) {
            throw new NotHere('origin');
        }
    }

    /** Whether `origin` is `http://` or `https://`, in any case, and an authority this answers at. */
    #answersOrigin(origin: string): boolean {
        const parts = cut(origin, '://');
        if (parts === undefined) {
            return false;
        }
        const [scheme, authority] = parts;
        const fallback = SCHEME_PORTS.get(lower(scheme));
        return (
            fallback !== undefined &&
            !/[/?#@]/.test(authority) &&
            this.#answers(authority, fallback)
        );
    }

    /**
     * Whether `authority` names a host this answers to, at its port, a missing one `fallback`, or
     * refused where this is strict.
     */
    #answers(authority: string, fallback: number): boolean {
        let host: string;
        let port: number | undefined;
        try {
            [host, port] = hostAndPort(authority);
        } catch {
            return false;
        }
        const { strict, beyond, names } = this.#place;
        if ((port ?? (strict ? undefined : fallback)) !== this.#place.port) {
            return false;
        }
        const named = namedBy(host);
        if (named instanceof HostName) {
            return isLocalhost(named) || names.some((name) => name.same(named));
        }
        return (
            named !== undefined && (beyond || (strict ? STRICT.includes(host) : isLoopback(named)))
        );
    }
}

/**
 * Whether a request to `url` is to this machine itself, as the Rust crate's `stays_here` tells it: an
 * `http` or `https` URL whose host is `localhost` or a name under it, or a loopback address, whatever
 * its port. No network carries such a request, so it is sent where there is none.
 *
 * It is told by the host as it is written, so a name that a resolver leads to loopback is not. A URL
 * whose host two readers could read as two is not either, as `originOf` gives it no origin.
 */
export function staysHere(url: string): boolean {
    const found = agreed(url);
    const named = found === undefined ? undefined : namedBy(found[1]);
    if (named instanceof HostName) {
        return isLocalhost(named);
    }
    return named !== undefined && isLoopback(named);
}

/**
 * The address `host` is, one of IPv6 in brackets and one of IPv4 in none, or the name it is, where it
 * is either.
 */
function namedBy(host: string): Address | HostName | undefined {
    // A host that opens with `[` is read to its `]`, which ends it.
    if (host.startsWith('[')) {
        const address = addressOf(host.slice(1, -1));
        return address?.version() === 6 ? address : undefined;
    }
    return addressOf(host) ?? nameOf(host);
}

/** Whether `name` is `localhost` or a name under it. */
function isLocalhost(name: HostName): boolean {
    const folded = name.folded();
    return folded === 'localhost' || folded.endsWith('.localhost');
}

/** `text` as an address, where it is one as it is written, and nothing where it is not. */
export function addressOf(text: string): Address | undefined {
    try {
        return Address.read(text);
    } catch {
        return undefined;
    }
}

/** `text` as a host name, where it is one. */
function nameOf(text: string): HostName | undefined {
    try {
        return HostName.of(text);
    } catch {
        return undefined;
    }
}

/** Whether `address` is a loopback one, an IPv4-mapped one as the IPv4 address it maps. */
function isLoopback(address: Address): boolean {
    const unmapped = address.unmapped();
    const bytes = unmapped.bytes();
    return unmapped.version() === 4
        ? bytes[0] === 127
        : bytes.every((byte, at) => byte === (at === 15 ? 1 : 0));
}

/**
 * Whether a `Sec-Fetch-Site` says `cross-site`, in any case, or lists it among what it says: a field
 * sent twice is one list, and a request that says it came from another site anywhere in it is held
 * to that.
 */
function isCrossSite(site: string): boolean {
    return site.split(',').some((said) => lower(trimmed(said, ' \t')) === 'cross-site');
}
