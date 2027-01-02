// Where a WebSocket's URL leads, read once for every reader, as the Rust crate's `Place` reads it:
// a client dials the host and port and writes the path, a host that upgrades a request itself asks
// for the web URL, and a policy judges that web URL, so each takes the URL from here.

import { lower, thrownAs } from '@nightworksio/lunarlight-shared';
import { AuthorityError, hostAndPort } from '@nightworksio/lunarlight-http';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { SecretText } from '@nightworksio/lunarlight-secret';

import * as messages from './messages.ts';

/** Why a URL is no WebSocket's a socket can be opened to, by the name it has in every language. */
export type NotASocketKind = 'scheme' | 'user' | 'host' | 'port' | 'target';

const SAID: Readonly<Record<NotASocketKind, () => Message>> = {
    scheme: messages.urlScheme,
    user: messages.urlUser,
    host: messages.urlHost,
    port: messages.urlPort,
    target: messages.urlTarget,
};

/**
 * Why a URL is no WebSocket's that a socket can be opened to. It says what is wrong and never what
 * the URL says: a URL may carry a ticket, or a user and a password.
 */
export class NotASocket extends Error implements Says {
    override readonly name = 'NotASocket';
    /** What it says, in no language. */
    readonly said: Said;
    /** What is wrong, the same in every language. */
    readonly kind: NotASocketKind;

    /** @internal */
    constructor(kind: NotASocketKind) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

/**
 * Where a WebSocket's URL leads, as RFC 6455 §3 writes one: whether it is secured, its host and port
 * as a dial takes them, the authority as the `Host` header writes it, and the path and query asked
 * for. The path and query may hold a ticket, so they are behind {@link Place.target}, and what Node
 * shows of it is where it leads alone.
 */
export class Place {
    /** Whether it is secured with TLS from its first byte: whether the URL is a `wss:` one. */
    readonly secured: boolean;
    /** The host, as a dial takes it: an IPv6 address without its brackets. */
    readonly host: string;
    /** The port: the URL's, or 443 for `wss:` and 80 for `ws:`. */
    readonly port: number;
    /** The host and the port as the URL writes them, which is what the `Host` header carries. */
    readonly authority: string;
    readonly #target: string;

    private constructor(
        secured: boolean,
        host: string,
        port: number,
        authority: string,
        target: string,
    ) {
        this.secured = secured;
        this.host = host;
        this.port = port;
        this.authority = authority;
        this.#target = target;
    }

    /**
     * `url` read as a WebSocket's: `ws` or `wss` in any case, then `//`; an authority to the first
     * `/`, `?` or `#`, with no user, its host and port read as http's `hostAndPort` reads them; and
     * a path and query of visible ASCII, the fragment never sent.
     *
     * @throws {NotASocket} where it is none a socket can be opened to
     * @internal
     */
    static read(url: string): Place {
        const colon = url.indexOf(':');
        const scheme = lower(url.slice(0, colon));
        if ((scheme !== 'ws' && scheme !== 'wss') || !url.startsWith('//', colon + 1)) {
            throw new NotASocket('scheme');
        }
        const secured = scheme === 'wss';
        const rest = url.slice(colon + 3);
        const end = rest.search(/[/?#]/);
        const authority = end < 0 ? rest : rest.slice(0, end);
        const after = rest.slice(authority.length);
        if (authority.includes('@')) {
            throw new NotASocket('user');
        }
        let host: string;
        let port: number | undefined;
        try {
            [host, port] = hostAndPort(authority);
        } catch (error) {
            throw new NotASocket(thrownAs(error, AuthorityError).kind);
        }
        const fragment = after.indexOf('#');
        const asked = fragment < 0 ? after : after.slice(0, fragment);
        const target = asked.startsWith('/') ? asked : `/${asked}`;
        if (!/^[\x21-\x7e]*$/.test(target)) {
            throw new NotASocket('target');
        }
        // `hostAndPort` writes an IPv6 address in its brackets, and no other host has one.
        const unbracketed = host.startsWith('[') ? host.slice(1, -1) : host;
        return new Place(secured, unbracketed, port ?? (secured ? 443 : 80), authority, target);
    }

    /** The path and the query asked for, from the `/` that begins them, without the fragment. */
    target(): string {
        return this.#target;
    }

    /** Where it leads, and nothing of the path and query. */
    toJSON(): object {
        return { secured: this.secured, host: this.host, port: this.port };
    }
}

/** The schemes a WebSocket's URL is read with, each beside the web scheme it shares a host and port rules with. */
const AS_WEB: readonly (readonly [string, string])[] = [
    ['ws', 'http'],
    ['wss', 'https'],
];

/** The same, back. */
const AS_SOCKET: readonly (readonly [string, string])[] = [
    ['http', 'ws'],
    ['https', 'wss'],
];

/**
 * `url` with its scheme replaced as `schemes` pair them, any case of it matched, or nothing where it
 * has none of them. The scheme is in the first piece of the text, and where that piece is a secret,
 * the piece with its scheme replaced is derived from it: named as the secret is, and bound to the
 * hosts the secret is.
 */
function rescheme(
    url: SecretText,
    schemes: readonly (readonly [string, string])[],
): SecretText | undefined {
    const [first, ...rest] = url.segments;
    if (first === undefined) {
        return undefined;
    }
    const text = typeof first === 'string' ? first : first.expose();
    const pair = schemes.find(([from]) => lower(text.slice(0, from.length + 1)) === `${from}:`);
    if (pair === undefined) {
        return undefined;
    }
    const [from, to] = pair;
    const replaced = `${to}${text.slice(from.length)}`;
    return new SecretText([
        typeof first === 'string' ? replaced : first.derived(replaced),
        ...rest,
    ]);
}

/** `url`, a WebSocket's, as the web URL it shares a host and a port with, its secrets where they were. */
export function webOf(url: SecretText): SecretText | undefined {
    return rescheme(url, AS_WEB);
}

/** `url`, a web URL, as the WebSocket URL it shares a host and a port with, its secrets where they were. */
export function socketOf(url: SecretText): SecretText | undefined {
    return rescheme(url, AS_SOCKET);
}
