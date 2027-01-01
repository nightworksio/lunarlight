// How a WebSocket is opened, as the Rust crate's `Handshake` writes it: where, with which headers
// and sub-protocols, and how long a message it reads.

import { lower, thrownAs } from '@nightworksio/lunarlight-shared';
import {
    HeaderError,
    MOST_RESPONSE,
    httpRequest,
    isToken,
    misdirected,
    shownProtocols,
} from '@nightworksio/lunarlight-http';
import {
    type Misdirected,
    SecretText,
    type SecretTextLike,
    inspectedAs,
} from '@nightworksio/lunarlight-secret';

import { NotASocket, Place, socketOf, webOf } from './place.ts';

/**
 * The most bytes of one message read where nothing says otherwise: larger than any message a chat
 * service's gateway sends, and a quarter of what a common client takes by default.
 */
export const MESSAGE: number = 16 * 1024 * 1024;

/**
 * The headers the protocol writes itself, which no header of the caller's stands in for: one that
 * did would change what is asked for, or answer for the server.
 */
const OWN: ReadonlySet<string> = new Set([
    'host',
    'upgrade',
    'connection',
    'sec-websocket-key',
    'sec-websocket-version',
    'sec-websocket-protocol',
    'sec-websocket-extensions',
]);

/**
 * The method a handshake is asked with (RFC 6455 §4.1). Its header is checked as `http` checks a
 * request's, which takes one.
 */
const METHOD = 'GET' satisfies 'GET';

/** The parts a handshake is made of, which a handshake changed is made of again. */
export interface Parts {
    readonly url: SecretText;
    readonly headers: readonly (readonly [string, SecretText])[];
    readonly refused: string | undefined;
    readonly protocols: readonly string[];
    readonly most: number;
    readonly cleartext: boolean;
}

/**
 * How a WebSocket is opened: where, with which headers and sub-protocols, and how long a message it
 * reads. Each step answers a new handshake.
 *
 * The URL is a `SecretText`, since a service may hand out a ticket to connect with in its query, and
 * the headers' values are too. A socket to a `ws:` URL is never secured, so it sends no secret in
 * its handshake unless the handshake {@link Handshake.cleartextAllowed allows cleartext}. A secret
 * bound to hosts is sent to no other, whatever the handshake allows, as
 * {@link Handshake.misdirected} says.
 */
export class Handshake {
    /** Where: a `wss:` URL, or a `ws:` one. */
    readonly url: SecretText;
    /** Headers sent with the handshake, beside the ones the protocol itself sends, in their order. */
    readonly headers: readonly (readonly [string, SecretText])[];
    /** The sub-protocols offered, in the order they are preferred. */
    readonly protocols: readonly string[];
    /** The most bytes of one message that are read; a longer one closes the socket with `1009`. */
    readonly most: number;
    /** Whether a secret may be sent before the socket is secured, which a `ws:` socket never is. */
    readonly cleartext: boolean;
    /** Why the first header given could not be written as one header, where one could not. */
    readonly #refused: string | undefined;

    /** A handshake to `url`, with no headers or sub-protocols, reading messages of up to {@link MESSAGE} bytes. */
    constructor(url: SecretTextLike, parts?: Parts) {
        const held = parts ?? {
            url: SecretText.of(url),
            headers: [],
            refused: undefined,
            protocols: [],
            most: MESSAGE,
            cleartext: false,
        };
        this.url = held.url;
        this.headers = held.headers;
        this.#refused = held.refused;
        this.protocols = held.protocols;
        this.most = held.most;
        this.cleartext = held.cleartext;
    }

    /** The same handshake with `changed` in place of what it holds. */
    #with(changed: Partial<Parts>): Handshake {
        return new Handshake(this.url, {
            url: this.url,
            headers: this.headers,
            refused: this.#refused,
            protocols: this.protocols,
            most: this.most,
            cleartext: this.cleartext,
            ...changed,
        });
    }

    /**
     * The same handshake, which also sends the header `name` with `value`. One that cannot be written
     * as one header is not sent, and the handshake says why in {@link Handshake.unsendable}.
     */
    header(name: string, value: SecretTextLike): Handshake {
        const text = SecretText.of(value);
        try {
            httpRequest({
                method: METHOD,
                url: SecretText.empty(),
                headers: [[name, text]],
                mostBytes: MOST_RESPONSE,
            });
        } catch (error) {
            return this.#with({ refused: this.#refused ?? thrownAs(error, HeaderError).message });
        }
        return this.#with({ headers: [...this.headers, [name, text]] });
    }

    /** The same handshake, which also offers the sub-protocol `name`, after any it offers already. */
    protocol(name: string): Handshake {
        return this.#with({ protocols: [...this.protocols, name] });
    }

    /** The same handshake, reading no message longer than `most` bytes. */
    atMost(most: number): Handshake {
        return this.#with({ most });
    }

    /** The same handshake, which may send a secret over a socket that is not secured, for a network nobody else is on. */
    cleartextAllowed(): Handshake {
        return this.#with({ cleartext: true });
    }

    /**
     * Where its URL leads, read as every reader reads it.
     *
     * @throws {NotASocket} where the URL is no WebSocket's a socket can be opened to
     */
    place(): Place {
        return Place.read(this.url.expose());
    }

    /**
     * The web URL its URL shares a host and a port with, `ws:` read as `http:` and `wss:` as
     * `https:`, its secrets where they were: what a policy judges.
     *
     * @throws {NotASocket} as {@link Handshake.place} does
     */
    web(): SecretText {
        this.place();
        return webOf(this.url) ?? fail('scheme');
    }

    /**
     * The same handshake, to the WebSocket URL that `web`, a web URL, shares a host and a port with.
     *
     * @throws {NotASocket} where `web` is no `http:` or `https:` URL, or the URL it makes is none a
     *   socket can be opened to
     */
    atWeb(web: SecretTextLike): Handshake {
        const url = socketOf(SecretText.of(web)) ?? fail('scheme');
        const handshake = this.#with({ url });
        handshake.place();
        return handshake;
    }

    /** Whether the socket is secured with TLS: whether its URL is a `wss:` one. */
    secured(): boolean {
        return lower(this.url.expose().slice(0, 4)) === 'wss:';
    }

    /** Whether the handshake itself carries a secret, in its URL or in a header's value. */
    holdsSecret(): boolean {
        return this.url.holdsSecret() || this.headers.some(([, value]) => value.holdsSecret());
    }

    /** Whether it would send a secret over a socket that is not secured, which it does not allow. */
    exposesSecret(): boolean {
        return !this.secured() && !this.cleartext && this.holdsSecret();
    }

    /**
     * The bound secret the handshake would take where it may not go, in its URL or in a header's
     * value, and the host, or nothing where each may go to the host its URL names.
     *
     * A secret bound to hosts is held to them here as a request holds one: the
     * {@link Handshake.web web} URL, which shares the socket's host, is judged by `http`'s
     * `misdirected`, the one place a bound secret is held to a URL, so a `wss:` socket is judged as
     * an `https:` request and a `ws:` one as plain `http`. A URL no socket can be opened to is
     * judged as it is written, and no socket is opened to it.
     *
     * What is written to the socket once it is open goes to the host the handshake was held to, and
     * to no other: a socket is not led elsewhere. So a secret written into a message is held to that
     * host by the handshake that opened the socket, where the handshake carries it or the caller
     * asks the secret's own `misdirected` for the host before it writes it.
     */
    misdirected(): Misdirected | undefined {
        return misdirected(
            httpRequest({ method: METHOD, url: this.#judged(), headers: this.headers }),
        );
    }

    /** The URL its secrets are held to: its web URL, or itself where no socket can be opened to it. */
    #judged(): SecretText {
        try {
            return this.web();
        } catch {
            return this.url;
        }
    }

    /**
     * Why its sub-protocols, its headers or its secrets cannot be sent as they are, or nothing where
     * they can, in the words of every language. A secret bound to hosts is sent to no other, as
     * {@link Handshake.misdirected} says, whatever the handshake allows.
     */
    unsendable(): string | undefined {
        if (!this.protocols.every((name) => isToken(name))) {
            return 'its sub-protocols cannot be sent';
        }
        if (this.#refused !== undefined) {
            return `a header cannot be sent: ${this.#refused}`;
        }
        const own = this.headers.find(([name]) => OWN.has(lower(name)));
        if (own !== undefined) {
            return `the header ${own[0]} is the handshake's own`;
        }
        const refused = this.misdirected();
        if (refused !== undefined) {
            return refused.toString();
        }
        return this.exposesSecret()
            ? 'it is not secured, so no secret is sent in its handshake'
            : undefined;
    }

    /**
     * Why the sub-protocols a server chose, as its answer lists them, are not what this handshake
     * offered, or nothing where they are: one of those offered, or none where none was.
     */
    unchosen(chosen: readonly string[]): string | undefined {
        if (chosen.length === 0) {
            return this.protocols.length === 0
                ? undefined
                : 'it chose none of the sub-protocols offered';
        }
        const [one, ...more] = chosen;
        return more.length === 0 && one !== undefined && this.protocols.includes(one)
            ? undefined
            : 'it chose a sub-protocol that was not offered';
    }

    /**
     * What it is, its URL without its credentials ({@link SecretText.withoutCredentials}) and its
     * headers by name, and a credential among its sub-protocols withheld.
     */
    toJSON(): object {
        return {
            url: this.url.withoutCredentials(),
            headers: this.headers.map(([name]) => name),
            protocols: shownProtocols(this.protocols),
            most: this.most,
            cleartext: this.cleartext,
        };
    }
}

inspectedAs(Handshake, 'Handshake', (handshake) => handshake.toJSON());

/** A refusal of the URL as no socket's, for `kind`. */
function fail(kind: 'scheme'): never {
    throw new NotASocket(kind);
}
