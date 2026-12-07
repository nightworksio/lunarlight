// What an ActivityPub id may be, and the origin it is on.
//
// An id is the URL a document is fetched from and the one name it is known by, so ids are
// compared as they are written. Were two spellings of one URL taken, a check that an id is on an
// origin could pass for one spelling while the fetch reached another. So an id is taken only where
// it is written exactly as the WHATWG URL parser writes it back: its scheme and host in lower
// case, no dot segment, no default port, and a host in ASCII. Its host is a name, never an
// address, and has no empty label, and it carries no user or password, which would be sent to
// whoever serves the id.

import { type Split, canonical } from './url.ts';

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
        return canonical(id, this.#http, this.#ports);
    }

    /** The origin of `id`, its scheme, its host and any port, where `id` is one these rules take. */
    origin(id: string): string | undefined {
        const split = this.split(id);
        return split === undefined ? undefined : `${split.scheme}://${authorityOf(split)}`;
    }

    /** Whether `one` and `other` are both ids these rules take, on one origin. */
    sameOrigin(one: string, other: string): boolean {
        const origin = this.origin(one);
        return origin !== undefined && origin === this.origin(other);
    }
}

/** The host and any port of an id, as its `Host` header names it. */
export function authorityOf(split: Split): string {
    return split.port === undefined ? split.host : `${split.host}:${split.port}`;
}

/** The document `id` is read from: the id without its fragment. A key's id is most often its actor's id and `#main-key`. */
export function documentOf(id: string): string {
    const at = id.indexOf('#');
    return at < 0 ? id : id.slice(0, at);
}
