// What an ActivityPub id may be, and the origin it is on.
//
// An id is the URL a document is fetched from and the one name it is known by, so ids are
// compared as they are written. Were two spellings of one URL taken, a check that an id is on an
// origin could pass for one spelling while the fetch reached another. So an id is taken only where
// it is written exactly as the WHATWG URL parser writes it back: its scheme and host in lower
// case, no dot segment and no default port. Its host is a name, never an
// address, and it carries no login, not even an empty one, as the http package finds a login in
// either reading of a URL: a login would be sent to whoever serves the id.
//
// The host is held to the host-name grammar `HostName` reads, as a WebFinger account's is, and
// not to the URL parser's wider one: a label is letters, digits and hyphens, at most 63 bytes,
// neither beginning nor ending with a hyphen. The URL parser takes `_` and a label of any length,
// which a resolver refuses or another server reads apart, so an id with such a host would name a
// document no one can fetch alike. The root's dot is no part of an id either: `social.example.`
// is a second spelling of `social.example`.

import { HostName, hasLogin, numeric, originOf } from '@nightworksio/lunarlight-http';

/** An id, split: its scheme, its host and its port where it names one. */
export interface Split {
    readonly scheme: string;
    readonly host: string;
    readonly port: string | undefined;
}

/** `text` read as the platform's WHATWG URL parser reads it, where it is a URL. */
export function parsed(text: string): URL | undefined {
    try {
        return new URL(text);
    } catch {
        return undefined;
    }
}

/**
 * Whether the host of `url` is a name, and not an address. An empty host, or one that ends in a
 * dot, has an empty last label, which is read as a number.
 */
export function named(url: URL): boolean {
    const last = url.hostname.slice(url.hostname.lastIndexOf('.') + 1);
    return !url.hostname.startsWith('[') && !numeric(last);
}

/**
 * What an id may be: an HTTPS URL with no port by default, and a plain HTTP one or one with a port
 * where a server under test is reached so.
 */
export class Ids {
    readonly #http: boolean;
    readonly #ports: boolean;

    /** HTTPS alone, at its own port: what a server on the open network serves its documents at. */
    constructor(http = false, ports = false) {
        this.#http = http;
        this.#ports = ports;
    }

    /** With plain HTTP taken as well, as a server under test is reached. */
    withHttp(): Ids {
        return new Ids(true, this.#ports);
    }

    /** With a port named in the id taken as well. */
    withPorts(): Ids {
        return new Ids(this.#http, true);
    }

    /** Whether plain HTTP is taken. */
    http(): boolean {
        return this.#http;
    }

    /** Whether a port named in the id is taken. */
    ports(): boolean {
        return this.#ports;
    }

    /** `id` split, where it is an id these rules take. */
    split(id: string): Split | undefined {
        const url = parsed(id);
        const scheme = url?.protocol.slice(0, -1);
        const sound =
            url !== undefined &&
            (scheme === 'https' || (this.#http && scheme === 'http')) &&
            named(url) &&
            url.href === id &&
            (this.#ports || url.port === '') &&
            !hasLogin(id) &&
            HostName.is(url.hostname);
        return sound
            ? { scheme, host: url.hostname, port: url.port === '' ? undefined : url.port }
            : undefined;
    }

    /**
     * The origin of `id`, its scheme, its host and any port, where `id` is one these rules take. It
     * is written as the http package writes an origin, so that one origin is compared with another
     * of one writer.
     */
    origin(id: string): string | undefined {
        return this.split(id) === undefined ? undefined : originOf(id);
    }

    /** Whether `one` and `other` are both ids these rules take, on one origin. */
    sameOrigin(one: string, other: string): boolean {
        const origin = this.origin(one);
        return origin !== undefined && origin === this.origin(other);
    }
}

/** The document `id` is read from: the id without its fragment. A key's id is most often its actor's id and `#main-key`. */
export function documentOf(id: string): string {
    const at = id.indexOf('#');
    return at < 0 ? id : id.slice(0, at);
}
