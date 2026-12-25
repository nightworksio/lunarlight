// Where a connection goes, and how it is secured as it opens, as the Rust crate's `Dial` writes it.

import { HostName, type HostNameError } from '@nightworksio/lunarlight-http';
import { Address } from '@nightworksio/lunarlight-ip';
import type { Misdirected, Secret, SecretBytes } from '@nightworksio/lunarlight-secret';

/** What a dial was given that no connection can be made to, by the name it has in every language. */
export type NotADialKind = 'host' | 'port';

/** What a dial was given that no connection can be made to. It holds nothing of the host. */
export class NotADial extends Error {
    override readonly name = 'NotADial';
    /** What is wrong, the same in every language. */
    readonly kind: NotADialKind;

    /** @internal */
    constructor(kind: NotADialKind, why?: HostNameError) {
        super(
            kind === 'port'
                ? 'port 0 is no port a connection is made to'
                : `the host is neither an address nor a host name: ${String(why?.message)}`,
        );
        this.kind = kind;
    }
}

/**
 * Where a connection goes, and how it is secured as it opens: with TLS from its first byte, as SMTP's
 * port 465 is, or plain, as port 587 is before `STARTTLS`. Either way the certificate is checked for
 * the host named here, and a plain connection writes no secret until it is secured unless the dial
 * {@link Dial.cleartextAllowed allows cleartext}.
 */
export class Dial {
    /** The host, as a name is written or as an address is: IPv6 without its brackets. */
    readonly host: string;
    /** The address the host is written as, where it is one. */
    readonly address: Address | undefined;
    /** The port, never 0. */
    readonly port: number;
    /** Whether the connection is secured with TLS from its first byte. */
    readonly opensSecured: boolean;
    /** Whether a secret may be written over it before it is secured. */
    readonly allowsCleartext: boolean;

    private constructor(
        host: string,
        address: Address | undefined,
        port: number,
        tls: boolean,
        cleartext: boolean,
    ) {
        this.host = host;
        this.address = address;
        this.port = port;
        this.opensSecured = tls;
        this.allowsCleartext = cleartext;
    }

    /**
     * A connection to `host` on `port`, secured with TLS from its first byte. `host` is a host name
     * as DNS writes it, or an address written as one is: four decimal numbers, or IPv6 text with or
     * without its brackets; `127.1` is neither.
     *
     * @throws {NotADial} where `host` is neither, or `port` is 0
     * @throws {RangeError} where `port` is no whole number from 0 to 65535
     */
    static tls(host: string, port: number): Dial {
        return Dial.#made(host, port, true);
    }

    /**
     * A connection to `host` on `port` that opens plain, and may be turned to TLS in place by its
     * protocol, or never is. `host` is read as {@link Dial.tls} reads it.
     *
     * @throws {NotADial} as {@link Dial.tls} does
     * @throws {RangeError} as {@link Dial.tls} does
     */
    static plain(host: string, port: number): Dial {
        return Dial.#made(host, port, false);
    }

    static #made(host: string, port: number, tls: boolean): Dial {
        if (!Number.isInteger(port) || port < 0 || port > 65_535) {
            throw new RangeError('a port is a whole number from 0 to 65535');
        }
        if (port === 0) {
            throw new NotADial('port');
        }
        const address = addressOf(host);
        if (address === undefined) {
            try {
                HostName.of(host);
            } catch (error) {
                throw new NotADial('host', error as HostNameError);
            }
        }
        return new Dial(address?.toString() ?? host, address, port, tls, false);
    }

    /** The same dial, which may write a secret before it is secured, for a network nobody else is on. */
    cleartextAllowed(): Dial {
        return new Dial(this.host, this.address, this.port, this.opensSecured, true);
    }

    /**
     * Why `secret` may not be written to this connection, or nothing where it may: a secret bound
     * to hosts goes to the dial's host where it is one of them, and only once the connection is
     * `secured`, unless its binding takes a plain one.
     *
     * A dial carries no secret itself: its protocol writes one after it opens, such as a password
     * once `STARTTLS` is done. So the protocol asks this before it writes, and says whether TLS is
     * on by then. It is `secret`'s one judgement, asked of the dial's host, so a connection and a
     * request are held to a binding alike. Whether the dial
     * {@link Dial.cleartextAllowed allows cleartext} changes nothing here: where a bound secret may
     * go is its binding's to say.
     */
    misdirected(secret: Secret | SecretBytes, secured: boolean): Misdirected | undefined {
        return secret.misdirected(this.host, secured);
    }

    /** Where it goes, as an error names it: the host and the port, an IPv6 address in brackets. */
    place(): string {
        return this.host.includes(':')
            ? `[${this.host}]:${String(this.port)}`
            : `${this.host}:${String(this.port)}`;
    }
}

/**
 * The address `text` is written as, where it is one: IPv6 in brackets, or an address without them,
 * read strictly. A text in brackets that holds no IPv6 address is read as a name, which refuses it.
 */
function addressOf(text: string): Address | undefined {
    const bracketed = text.startsWith('[') && text.endsWith(']');
    try {
        const address = Address.read(bracketed ? text.slice(1, -1) : text);
        return bracketed && !address.toString().includes(':') ? undefined : address;
    } catch {
        return undefined;
    }
}
