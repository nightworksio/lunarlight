// The hosts a secret may be sent to, and why a request that would send it anywhere else is
// refused, as the Rust crate `lunarlight-secret` holds them in its `bound` module.
//
// A key is read under a name a configuration gives, and sent to a URL the same configuration
// gives. A change that keeps the name and writes another URL sends the real key to whoever answers
// there, and nothing in the key says it was never meant for them. So the code that reads a secret
// says where it may go, in its own source and not in the configuration, and the secret carries
// that with it: `Bound` is the hosts, and every type a secret reaches a request through asks it
// before the request leaves, and again before a redirect is followed.
//
// A host is written as a list of hosts writes one: a host name as DNS writes it, with a name in
// another script written in its ASCII form, its A-labels (`xn--bcher-kva.example`), or an address
// written as an address is, `192.88.99.10` or `[2000::7]`. It is matched exactly. There are no
// wildcards: `api.example` lets neither `www.api.example` nor `example` through, because whoever
// can make a name beneath a listed one would otherwise be listed too. Case does not count, one dot
// of the root after the last label is left out on both sides, and an IPv6 address is the same
// address however its groups are written.
//
// A port is no part of a host: a secret bound to a host goes to any port of it, since the machine
// is the same and the port is the URL's to say. The scheme is `https`, and plain `http` only where
// the binding says so, because a secret sent in the clear is read by whoever is on the way,
// whatever host it was meant for.
//
// The host a request is sent to is held to the same grammar: one that is not written as a name or
// an address is on no list, so a secret bound to hosts does not go there. A spelling only a URL
// parser settles, such as `127.1`, is refused rather than read into the address it stands for.

import {
    type HostNameFault,
    RefusedAt,
    byUnits,
    hostNameFault,
    lower,
} from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { keptAsAscii } from '@nightworksio/lunarlight-idna';
import { Address } from '@nightworksio/lunarlight-ip';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as hostName from './host-name.ts';
import * as messages from './messages.ts';

/**
 * What is wrong with a text that is no host on a list, by its name in every language: a fault of
 * a host's name, as the host name's own check names it; `address`, where it is bracketed or ends
 * in a number, as an address does, and is not written as an address is; or `unreached`, where it
 * is a host name with an A-label that writes no name a client takes, such as `xn--a`, so no
 * request reaches it.
 */
export type HostFault = HostNameFault | 'address' | 'unreached';

/** What each fault of a host's name says, in the host name's own words. */
const NAMES: Readonly<Record<HostNameFault, () => Message>> = {
    empty: hostName.hostEmpty,
    too_long: hostName.hostTooLong,
    empty_label: hostName.hostEmptyLabel,
    label_too_long: hostName.hostLabelTooLong,
    character: hostName.hostCharacter,
    hyphen: hostName.hostHyphen,
    numeric: hostName.hostNumeric,
};

/**
 * What is wrong with a text refused as a host's name for `fault`, without the byte it is at: what
 * every package that refuses one says of it, as a message.
 */
export function hostNameMessage(fault: HostNameFault): Message {
    return NAMES[fault]();
}

/**
 * What is wrong with a text refused for `fault`, as a sentence without its full stop and without
 * the byte it is at. A name's fault is said in the host name's own words.
 */
function says(fault: HostFault): Message {
    switch (fault) {
        case 'address':
        // One that ends in a number is read as an address, and is none.
        case 'numeric':
            return messages.hostAddress();
        case 'unreached':
            return messages.hostUnreached();
        default:
            return hostNameMessage(fault);
    }
}

/**
 * Why a text is no host on a list: what is wrong with it and the byte of it the fault is at. It
 * says what is wrong and not what the text says: a text that is no host may be a whole URL, and a
 * URL may carry a credential.
 */
export class HostError extends RefusedAt<HostFault> {
    override readonly name = 'HostError';

    /** @internal */
    constructor(kind: HostFault, at: number) {
        super(kind, says(kind).english, at);
    }
}

/**
 * A host as a list of hosts writes one, in the form it is matched in: a host name in lower case
 * without the dot of the root, an IPv4 address in its four numbers, or an IPv6 address in
 * brackets, as RFC 5952 writes one.
 *
 * It is the one reading of a host on a list, for the hosts a secret is bound to and for every
 * other list that names hosts, so that all of them take and refuse the same entries. A host is no
 * secret: it is what a resolver is asked for in the open.
 */
export class Host {
    readonly #matched: string;
    /** What hosts are ordered by: names, then IPv4 addresses, then IPv6 addresses. */
    readonly #order: string;

    /** @internal */
    constructor(matched: string, order: string) {
        this.#matched = matched;
        this.#order = order;
    }

    /**
     * `text` as the host it names.
     *
     * An address is four decimal numbers from 0 to 255 with no zero before a digit, parted by dots,
     * or IPv6 text as RFC 4291 writes it, in brackets or without: the spellings the `ip` package's
     * `Address.read` reads, and nothing else. A name is a host name as DNS writes it, with one dot
     * of the root taken, held to the one grammar of a host's name.
     *
     * The grammar takes an A-label as written, and so does the URL Standard. Browsers and the Rust
     * clients read a name through UTS #46, which refuses an A-label that writes no name it takes:
     * a name it does not give back as written is one no request reaches, so it is refused rather
     * than listed. The `idna` package reads it over the tables the crate reads, so the answer is the
     * crate's on every platform, whatever its `URL` makes of an A-label.
     *
     * @throws {HostError} what is wrong with `text` and the byte of it the fault is at, where it is
     * neither; what is bracketed or ends in a number was meant as an address, and is refused as
     * one is, so its writer reads that it is the spelling that is wrong
     */
    static read(text: string): Host {
        const read = hostOrFault(text);
        if (read instanceof Host) {
            return read;
        }
        throw new HostError(read[0], read[1]);
    }

    /**
     * The order hosts are listed in, for a sort: names first, in the order of their bytes, then the
     * IPv4 addresses and then the IPv6 addresses, each by its number.
     */
    static inOrder(one: Host, other: Host): number {
        return byUnits(one.#order, other.#order);
    }

    /** The host, in the form it is matched in. */
    toString(): string {
        return this.#matched;
    }

    /** The host, in the form it is matched in. */
    toJSON(): string {
        return this.#matched;
    }
}

/**
 * `text` as the host it names, as {@link Host.read} reads it, or what is wrong with it and the
 * byte of it the fault is at.
 *
 * @internal
 */
export function hostOrFault(text: string): Host | readonly [HostFault, number] {
    const address = addressOf(text);
    if (address !== undefined) {
        const written = address.toString();
        const digits = hex(address.bytes());
        return address.version() === 4
            ? new Host(written, `1${digits}`)
            : new Host(`[${written}]`, `2${digits}`);
    }
    const fault = hostNameFault(text, { rooted: true });
    if (fault === undefined) {
        const folded = lower(text.endsWith('.') ? text.slice(0, -1) : text);
        return keptAsAscii(folded) ? new Host(folded, `0${folded}`) : ['unreached', 0];
    }
    return text.startsWith('[') || fault[0] === 'numeric' ? ['address', 0] : fault;
}

/**
 * `text` as an address, where it is written as one is, in brackets where it is an IPv6 address
 * written in them. An IPv4 address is never bracketed.
 */
function addressOf(text: string): Address | undefined {
    const bracketed = text.startsWith('[') && text.endsWith(']');
    let read: Address;
    try {
        read = Address.read(bracketed ? text.slice(1, -1) : text);
    } catch {
        return undefined;
    }
    return bracketed && read.version() === 4 ? undefined : read;
}

/**
 * An entry of the hosts a secret is bound to that is not a host.
 *
 * It says where the entry stands, what is wrong with it and the byte of the entry the fault is at,
 * and not what the entry says: an entry that is not a host may be a whole URL, and a URL may carry
 * a credential.
 */
export class BoundError extends Error implements Says {
    override readonly name = 'BoundError';
    /** The kind of the error, the name it has in every language. It has one; `reason` says what is wrong. */
    readonly kind = 'not_a_host';
    /** Where the entry stands in the list, the first being 1. */
    readonly place: number;
    /** What is wrong with the entry. */
    readonly reason: HostFault;
    /**
     * The byte of the entry the fault is at, the first being 0: where the entry is written as a
     * name, the byte the host name's check names; otherwise 0, where the host begins.
     */
    readonly at: number;
    /** What it says in no language. */
    readonly said: Said;

    /** @internal */
    constructor(place: number, reason: HostFault, at: number) {
        const message = messages.boundNotAHost(place, says(reason), at);
        super(message.english);
        this.said = message.said;
        this.place = place;
        this.reason = reason;
        this.at = at;
    }
}

/** Why a bound secret is not sent where a request would take it, by its name in every language. */
export type MisdirectedKind = 'hostless' | 'unlisted' | 'plain';

/**
 * A request that would send a bound secret to a host it is not bound to, or in the clear, and so
 * is not sent.
 *
 * It names the secret by the name its configuration gives it and the host by the form it is
 * matched in, and holds no value: a secret's name is what it is shown as wherever it would be, and
 * a host is what a resolver is asked for in the open.
 */
export class Misdirected implements Says {
    /**
     * Why the secret is not sent: `hostless`, where the request's URL has no host that every reader
     * of it finds, or one that is not written as a name or an address is; `unlisted`, where the
     * host is not one the secret is bound to; `plain`, where it is one, and the request is plain
     * `http`, which the binding does not take.
     */
    readonly kind: MisdirectedKind;
    /** The name of the secret, where it has one. */
    readonly secretName: string | undefined;
    /**
     * The host the request would have taken the secret to, in the form it is matched in. Nothing
     * where the URL has none that can be read (`hostless`): what stands in a host's place there is
     * not shown.
     */
    readonly host: string | undefined;
    readonly #message: Message;

    /** @internal */
    constructor(
        kind: MisdirectedKind,
        secretName: string | undefined,
        host: string | undefined,
        refusal: Message,
    ) {
        this.kind = kind;
        this.secretName = secretName;
        this.host = host;
        this.#message =
            secretName === undefined ? refusal : messages.misdirectedNamed(refusal, secretName);
    }

    /** Why the secret is not sent, as a sentence without its full stop: the secret's name and the host, and no value. */
    toString(): string {
        return this.#message.english;
    }

    /** What it says in no language. */
    get said(): Said {
        return this.#message.said;
    }
}

/**
 * The only hosts a secret may be sent to, and whether it may go to them over plain `http`.
 *
 * It is made by the code that reads the secret, which knows the service the secret is for, and is
 * carried by the secret from then on (`Secret.boundTo`). An empty list lets the secret go nowhere:
 * a list that came out empty is a mistake, and reading it as no list would let the secret go
 * anywhere.
 */
export class Bound {
    /** Each host once, in the order {@link Host.inOrder} puts them in. */
    readonly #hosts: readonly Host[];
    readonly #plain: boolean;

    private constructor(hosts: readonly Host[], plain: boolean) {
        this.#hosts = hosts;
        this.#plain = plain;
    }

    /**
     * The hosts `hosts`, each a host name or an address as {@link Host.read} reads one, reached over
     * `https` alone.
     *
     * @throws {BoundError} where an entry is not a host on its own: it is empty, or carries a
     * scheme, a port, a path or a user, or is neither a host name nor an address written as one is.
     * Refused here, where the secret is bound, so that a mistyped entry cannot sit in the list
     * matching nothing while its writer believes the host is allowed. A `*` is refused for the same
     * reason: it was meant as a wildcard, and there are none. The error says which entry, what is
     * wrong with it and the byte it is at, and never the entry.
     */
    static of(hosts: Iterable<string>): Bound {
        const read = new Map<string, Host>();
        let place = 0;
        for (const entry of hosts) {
            place += 1;
            const host = hostOrFault(entry);
            if (!(host instanceof Host)) {
                throw new BoundError(place, host[0], host[1]);
            }
            read.set(host.toString(), host);
        }
        return new Bound(
            [...read.values()].sort((one, other) => Host.inOrder(one, other)),
            false,
        );
    }

    /**
     * The same hosts, reached over plain `http` as well as `https`: for a service on a network the
     * caller trusts that serves no TLS, or a stand-in for one that listens on this machine in a
     * test.
     *
     * Said here and nowhere else, so that a URL written with `http` where `https` was meant does
     * not send the secret in the clear.
     */
    overPlain(): Bound {
        return new Bound(this.#hosts, true);
    }

    /** Every host, in the form it is matched in, in order. */
    hosts(): Host[] {
        return [...this.#hosts];
    }

    /** Whether the secret may go over plain `http`. */
    takesPlain(): boolean {
        return this.#plain;
    }

    /**
     * What both this and `other` let through: the hosts that are on both lists, over plain `http`
     * only where both take it.
     *
     * It is the binding of a value made from two secrets, which may go only where each of them may,
     * and of a secret bound a second time: a binding is narrowed and never widened.
     */
    narrowed(other: Bound): Bound {
        return new Bound(
            this.#hosts.filter((host) => other.#lists(host)),
            this.#plain && other.#plain,
        );
    }

    /**
     * Whether a secret bound to these hosts may be sent to `host`, the host of a request's URL as it
     * is written, over `https` where `secure` says so and over plain `http` otherwise. Nothing for
     * `host` is a URL with no host that every reader of it finds.
     *
     * For an application that judges a URL before it stores it, by the rule a request is held to.
     */
    admits(host: string | undefined, secure: boolean): boolean {
        return this.judged(undefined, host, secure) === undefined;
    }

    /** Whether `other` lets the same hosts through, and takes plain `http` where this does. */
    sameAs(other: Bound): boolean {
        return this.#written() === other.#written();
    }

    /** The hosts in the form they are matched in, in order, and whether it takes plain `http`. */
    toJSON(): { readonly hosts: readonly string[]; readonly plain: boolean } {
        return { hosts: this.#hosts.map(String), plain: this.#plain };
    }

    /**
     * Why the secret named `name` may not be sent to `host`, or nothing where it may: the one
     * judgement every check of a bound secret makes, so that no two of them answer differently for
     * one request.
     *
     * The host is read first, so a request over plain `http` to a host that is not listed is
     * refused for the host.
     *
     * @internal
     */
    judged(
        name: string | undefined,
        host: string | undefined,
        secure: boolean,
    ): Misdirected | undefined {
        const read = host === undefined ? undefined : hostOrFault(host);
        if (!(read instanceof Host)) {
            return new Misdirected('hostless', name, undefined, messages.misdirectedHostless());
        }
        const to = read.toString();
        if (!this.#lists(read)) {
            return new Misdirected('unlisted', name, to, messages.misdirectedUnlisted(to));
        }
        return secure || this.#plain
            ? undefined
            : new Misdirected('plain', name, to, messages.misdirectedPlain(to));
    }

    /** Whether `host` is one of the hosts. */
    #lists(host: Host): boolean {
        return this.#hosts.some((held) => held.toString() === host.toString());
    }

    /** The binding as one text no other binding is written as: no host holds a space. */
    #written(): string {
        return [String(this.#plain), ...this.#hosts.map(String)].join(' ');
    }
}

/** Whether `one` and `other` are the same binding, or both are none. */
export function sameBound(one: Bound | undefined, other: Bound | undefined): boolean {
    return one === undefined || other === undefined ? one === other : one.sameAs(other);
}

/**
 * A bound secret that something carries, by its name and its hosts alone: what a request keeps of a
 * secret written into a part of it that holds no secret as a value of its own, such as a body that
 * is bytes.
 *
 * It holds no value, so keeping one beside the bytes holds the secret once, and it can be shown.
 */
export class Carried {
    /** The name the secret's configuration gives it, where it has one. */
    readonly name: string | undefined;
    /** The hosts the secret may be sent to. */
    readonly bound: Bound;

    /** @internal */
    constructor(name: string | undefined, bound: Bound) {
        this.name = name;
        this.bound = bound;
    }

    /**
     * What a secret named `name` and bound to `bound` is carried as, or nothing where it is bound
     * to no hosts, since there is nothing to hold it to.
     *
     * @internal
     */
    static of(name: string | undefined, bound: Bound | undefined): Carried | undefined {
        return bound === undefined ? undefined : new Carried(name, bound);
    }

    /**
     * Why the secret may not be sent to `host` over `https`, where `secure` says so, or plain
     * `http`, or nothing where it may, as `Secret.misdirected` answers for the secret itself.
     */
    misdirected(host: string | undefined, secure: boolean): Misdirected | undefined {
        return this.bound.judged(this.name, host, secure);
    }
}
