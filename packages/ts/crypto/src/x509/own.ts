// An authority of the caller's own: a certificate that says its key may sign others, signed by that
// key itself, for an `Authority` to issue under, as the Rust crate's `x509::SelfSignedAuthority`
// makes it, byte for byte.

import { type Bytes, hostNameFault, utf8 } from '@nightworksio/lunarlight-shared';

import type { Algorithm } from '../algorithm.ts';
import { SEQUENCE, explicit, implicit, integer, write } from '../der.ts';
import type { Sign } from '../jws.ts';
import type { PrivateKey } from '../private.ts';
import type { Certificate } from '../x509.ts';
import {
    BASIC_CONSTRAINTS,
    type Dates,
    KEY_USAGE,
    LAST_SECOND,
    MadeError,
    NAME_CONSTRAINTS,
    type PublicOf,
    type Purpose,
    certificateOf,
    commonName,
    datesOf,
    extension,
    identified,
    keyPurposes,
    signedPart,
    subjectNamed,
    under,
} from './made.ts';
import { MOST_NAMES } from './names.ts';

/** The key usage of an authority's key: `keyCertSign` and `cRLSign`, the last bit unused. */
const SIGNS_CERTIFICATES = Uint8Array.of(0x03, 0x02, 0x01, 0x06);

/** The `BOOLEAN` true of an authority's basic constraints. */
const AN_AUTHORITY = Uint8Array.of(0x01, 0x01, 0xff);

/** The longest path an authority writes: the most a `u32` holds. */
const MOST_PATH = 0xff_ff_ff_ff;

/** The subtree of a network as an `iPAddress`, and whether it is one of IPv4. */
let writtenOf: (network: Network) => readonly [Bytes, boolean];

/**
 * A network an authority may vouch for the addresses of: an address, and how many of its first bits
 * every address in it starts with.
 */
export class Network {
    readonly #base: Bytes;
    readonly #four: boolean;

    private constructor(base: Bytes, four: boolean) {
        this.#base = base;
        this.#four = four;
    }

    static {
        writtenOf = (network) => [network.#base, network.#four];
    }

    /**
     * The network of the addresses whose first `bits` bits are those of `octets`, four bytes of IPv4
     * or sixteen of IPv6, as `192.168.1.0/24` writes one, or that address alone where `bits` is left
     * out. It throws the {@link MadeError} `network` for bytes of another length, more bits than the
     * address has, or one set past them, which would name one address and permit others.
     */
    static of(octets: Uint8Array, bits: number = octets.length * 8): Network {
        const four = octets.length === 4;
        const whole = Number.isInteger(bits) && bits >= 0 && bits <= octets.length * 8;
        if (!whole || (!four && octets.length !== 16)) {
            throw new MadeError('network');
        }
        const mask = Uint8Array.from(octets, (_, at) => maskOf(bits - at * 8));
        if (octets.some((octet, at) => (octet & ~Number(mask[at])) !== 0)) {
            throw new MadeError('network');
        }
        return new Network(write(implicit(7), octets, mask), four);
    }
}

/** The byte whose first `bits` bits are ones, none of them below zero bits and all past eight. */
function maskOf(bits: number): number {
    return 0xff & ~(0xff >> Math.min(Math.max(bits, 0), 8));
}

/** What an authority to be made holds, which each of its methods copies with one part changed. */
interface Asked {
    readonly commonName: string;
    readonly permitted: readonly string[];
    readonly networks: readonly Network[];
    readonly purposes: readonly Purpose[];
    readonly pathLength: number;
    readonly dates: Dates;
    readonly algorithm: Algorithm | undefined;
}

/**
 * An authority to be made, signed by its own key: its name, the hosts and the addresses it may vouch
 * for, how many authorities may stand below it, the dates it holds between, the purposes of the keys
 * below it and the algorithm it is signed under.
 *
 * Whoever trusts an authority takes every certificate it signs, so one that a household or a test
 * puts on a phone is, unless it says otherwise, one that can vouch for a bank. Two things it writes
 * itself keep it to its own, each critical, so that a reader that does not know one refuses the
 * authority rather than pass over it: what it may vouch for (RFC 5280, section 4.2.1.10), a host's
 * name being within `home.example` where it is that name or has labels before it, and an address
 * within a {@link Network}; and how many authorities may stand between it and a certificate for a
 * key (section 4.2.1.9), none unless {@link SelfSignedAuthority.withPathLength} says more. One that
 * may vouch for anything is asked for as such, {@link SelfSignedAuthority.ofAnyName}.
 *
 * What it is not given is excluded whole, every host, IPv4 and IPv6 each by itself, as RFC 5280
 * constrains each kind by itself and the CA/Browser Forum's Baseline Requirements have a constrained
 * authority write it (section 7.1.2.5.2). Mailboxes and URIs stay open, which no client takes for the
 * host it connects to and for which RFC 5280 gives no name that means every one: an authority
 * trusted for TLS is not to be trusted for mail or for services that name each other by URI.
 *
 * A `Check` holds a chain to the names, the addresses and the path length, and reads no purpose;
 * OpenSSL holds one to all of them. `rustls-webpki` keeps of a root its name constraints alone, and
 * never sees its path length or its purposes. Java's PKIX validator reads none of them of a root.
 *
 * What is written is fixed by what is asked, so every implementation writes the same bytes for the
 * same key, name and dates: the serial number, the dates, the key's identifier and the signature as
 * `SelfSigned` writes them; the issuer and the subject its common name alone; and the extensions:
 * basic constraints, critical; key usage, critical, that it signs certificates and revocation lists
 * and nothing else; the extended key usage, where it names a purpose; the name constraints,
 * critical, where it may not vouch for anything, the hosts permitted, the networks, and then what
 * is excluded; and the key's identifier.
 */
export class SelfSignedAuthority {
    readonly #asked: Asked;

    private constructor(asked: Asked) {
        this.#asked = asked;
    }

    /**
     * An authority of the common name `name` that may vouch for the hosts of `hosts` and those below
     * them, and for the addresses in `networks`, and for no other host or address, holding from the
     * Unix epoch to {@link LAST_SECOND}, with no authority below it. It throws the {@link MadeError}
     * `common_name` where `name` is empty, longer than `MOST_COMMON_NAME` characters, or holds a
     * control character; `name` where one of `hosts` is no host's name, a wildcard and a name that
     * starts with a dot among them, as each name permits those below it; and
     * `unreadable_constraints` where there is neither a host nor a network, or more than
     * {@link MOST_NAMES} of both together.
     */
    static permitting(
        name: string,
        hosts: readonly string[],
        networks: readonly Network[] = [],
    ): SelfSignedAuthority {
        const asked = SelfSignedAuthority.ofAnyName(name).#asked;
        const most = MOST_NAMES - networks.length;
        for (const [at, host] of hosts.entries()) {
            if (hostNameFault(host) !== undefined) {
                throw new MadeError('name');
            }
            if (at >= most) {
                throw new MadeError('unreadable_constraints');
            }
        }
        if (hosts.length + networks.length === 0 || most < 0) {
            throw new MadeError('unreadable_constraints');
        }
        return new SelfSignedAuthority({
            ...asked,
            permitted: [...hosts],
            networks: [...networks],
        });
    }

    /**
     * An authority of the common name `name` that may vouch for any name and any address there is:
     * whoever holds its key is every host there is to whoever trusts it. It throws the
     * {@link MadeError} `common_name` as {@link SelfSignedAuthority.permitting} does.
     */
    static ofAnyName(name: string): SelfSignedAuthority {
        return new SelfSignedAuthority({
            commonName: commonName(name),
            permitted: [],
            networks: [],
            purposes: [],
            pathLength: 0,
            dates: datesOf(0, LAST_SECOND),
            algorithm: undefined,
        });
    }

    /**
     * The same authority, with at most `longest` authorities between it and a certificate for a key.
     * It throws a `RangeError` where that is not a whole number a `u32` holds.
     */
    withPathLength(longest: number): SelfSignedAuthority {
        if (!Number.isInteger(longest) || longest < 0 || longest > MOST_PATH) {
            throw new RangeError('a path length is a whole number from 0 to 4294967295');
        }
        return new SelfSignedAuthority({ ...this.#asked, pathLength: longest });
    }

    /**
     * The same authority, holding from the second `notBefore` to the second `notAfter`, both
     * included, each in whole seconds since the Unix epoch. It throws the {@link MadeError} `dates`
     * as `SelfSigned.holding` does.
     */
    holding(notBefore: number, notAfter: number): SelfSignedAuthority {
        return new SelfSignedAuthority({ ...this.#asked, dates: datesOf(notBefore, notAfter) });
    }

    /**
     * The same authority, with the keys below it for `purposes` alone: an extended key usage of its
     * own, and none where they are none, which is how it is made. RFC 5280 (section 4.2.1.12) says
     * nothing of what the usage means in an authority's certificate; OpenSSL holds each certificate
     * of a chain to it, the root among them, where it is asked about a purpose. The Baseline
     * Requirements ask it of an authority below a root and forbid it in a root's own certificate
     * (section 7.1.2.1.2), which an authority here is, so it is left out unless it is named. A
     * `Check` does not read it.
     */
    forPurposes(purposes: readonly Purpose[]): SelfSignedAuthority {
        return new SelfSignedAuthority({ ...this.#asked, purposes: [...purposes] });
    }

    /** The same authority, signed under `algorithm`, as `SelfSigned.signedUnder` has it. */
    signedUnder(algorithm: Algorithm): SelfSignedAuthority {
        return new SelfSignedAuthority({ ...this.#asked, algorithm });
    }

    /**
     * The authority's certificate, signed by `sign` with `key`, which it is made for: its public half
     * is the one `publicOf` works out. It throws what `SelfSigned.sign` does.
     */
    async sign(sign: Sign, publicOf: PublicOf, key: PrivateKey): Promise<Certificate> {
        const { algorithm, commonName: name, dates } = this.#asked;
        const signed = under(algorithm, key.kind());
        const spki = (await publicOf(key)).toSpki();
        const tbs = signedPart(signed.identifier, spki, {
            subject: subjectNamed(name),
            dates,
            extensions: this.#extensions(spki),
        });
        return certificateOf(signed, sign, key, tbs);
    }

    /** The `SEQUENCE` of the extensions of the authority whose key's `SubjectPublicKeyInfo` is `spki`. */
    #extensions(spki: Bytes): Bytes {
        const { pathLength, permitted, networks, purposes } = this.#asked;
        const length = integer(fourBytes(pathLength));
        const written = [
            extension(BASIC_CONSTRAINTS, true, write(SEQUENCE, AN_AUTHORITY, length)),
            extension(KEY_USAGE, true, SIGNS_CERTIFICATES),
            ...keyPurposes(purposes),
        ];
        if (permitted.length + networks.length > 0) {
            written.push(extension(NAME_CONSTRAINTS, true, constraintsOf(permitted, networks)));
        }
        return write(SEQUENCE, ...written, identified(spki));
    }
}

/** Every address of IPv4, and every one of IPv6, each as an address and a mask of zeros. */
const EVERY_FOUR = write(implicit(7), new Uint8Array(8));
const EVERY_SIX = write(implicit(7), new Uint8Array(32));

/**
 * The `NameConstraints` of an authority that may vouch for `hosts` and `networks`: what it permits,
 * and then, whole, each kind it is given none of.
 */
function constraintsOf(hosts: readonly string[], networks: readonly Network[]): Bytes {
    const host = (name: string): Bytes => write(implicit(2), utf8(name));
    const given = networks.map(writtenOf);
    const permitted = [...hosts.map(host), ...given.map(([base]) => base)];
    const excluded = [
        ...(hosts.length === 0 ? [host('')] : []),
        ...(given.some(([, four]) => four) ? [] : [EVERY_FOUR]),
        ...(given.every(([, four]) => four) ? [EVERY_SIX] : []),
    ];
    const lists = [permitted, excluded].map((bases, at) =>
        bases.length === 0
            ? new Uint8Array()
            : write(explicit(at), ...bases.map((base) => write(SEQUENCE, base))),
    );
    return write(SEQUENCE, ...lists);
}

/** The four bytes of `value`, a whole number a `u32` holds, the greatest first. */
function fourBytes(value: number): Bytes {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, value);
    return bytes;
}
