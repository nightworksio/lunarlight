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
    certificateOf,
    commonName,
    datesOf,
    extension,
    identified,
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

/** What an authority to be made holds, which each of its methods copies with one part changed. */
interface Asked {
    readonly commonName: string;
    readonly permitted: readonly string[];
    readonly pathLength: number;
    readonly dates: Dates;
    readonly algorithm: Algorithm | undefined;
}

/**
 * An authority to be made, signed by its own key: its name, the names in DNS it may vouch for, how
 * many authorities may stand below it, the dates it holds between and the algorithm it is signed
 * under.
 *
 * Whoever trusts an authority takes every certificate it signs, so one that a household or a test
 * puts on a phone is, unless it says otherwise, one that can vouch for a bank. Two things it writes
 * itself keep it to its own, each critical, so that a reader that does not know one refuses the
 * authority rather than pass over it: the names it permits (RFC 5280, section 4.2.1.10), a host's
 * name being within `home.example` where it is that name or has labels before it; and how many
 * authorities may stand between it and a certificate for a key (section 4.2.1.9), none unless
 * {@link SelfSignedAuthority.withPathLength} says more. One that permits every name is asked for as
 * such, {@link SelfSignedAuthority.ofAnyName}.
 *
 * The names permitted are names in DNS alone: they do not keep it from vouching for an address, a
 * mailbox or a name of attributes, as RFC 5280 constrains each kind by itself. A `Check` holds a
 * chain to both, the authority being the root it is checked to or standing in the chain. A reader
 * that keeps of a root its name, its key and its name constraints, as `rustls-webpki` does, never
 * sees a root's path length; OpenSSL does.
 *
 * What is written is fixed by what is asked, so every implementation writes the same bytes for the
 * same key, name and dates: the serial number, the dates, the key's identifier and the signature as
 * `SelfSigned` writes them; the issuer and the subject its common name alone; and the extensions:
 * basic constraints, critical; key usage, critical, that it signs certificates and revocation lists
 * and nothing else; the name constraints, critical, where it permits some names alone; and the
 * key's identifier.
 */
export class SelfSignedAuthority {
    readonly #asked: Asked;

    private constructor(asked: Asked) {
        this.#asked = asked;
    }

    /**
     * An authority of the common name `name` that may vouch for the hosts of `names` and those below
     * them, and no other, holding from the Unix epoch to {@link LAST_SECOND}, with no authority below
     * it. It throws the {@link MadeError} `common_name` where `name` is empty, longer than
     * `MOST_COMMON_NAME` characters, or holds a control character; `name` where one of `names` is no
     * host's name, a wildcard and a name that starts with a dot among them, as each name permits
     * those below it; and `unreadable_constraints` where there are none, which would permit every
     * name, or more than {@link MOST_NAMES}.
     */
    static permitting(name: string, names: readonly string[]): SelfSignedAuthority {
        const asked = SelfSignedAuthority.ofAnyName(name).#asked;
        for (const [at, permitted] of names.entries()) {
            if (hostNameFault(permitted) !== undefined) {
                throw new MadeError('name');
            }
            if (at === MOST_NAMES) {
                throw new MadeError('unreadable_constraints');
            }
        }
        if (names.length === 0) {
            throw new MadeError('unreadable_constraints');
        }
        return new SelfSignedAuthority({ ...asked, permitted: [...names] });
    }

    /**
     * An authority of the common name `name` that may vouch for any name there is: whoever holds its
     * key is every host there is to whoever trusts it. It throws the {@link MadeError} `common_name`
     * as {@link SelfSignedAuthority.permitting} does.
     */
    static ofAnyName(name: string): SelfSignedAuthority {
        return new SelfSignedAuthority({
            commonName: commonName(name),
            permitted: [],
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
        const { permitted, pathLength } = this.#asked;
        const length = integer(fourBytes(pathLength));
        const written = [
            extension(BASIC_CONSTRAINTS, true, write(SEQUENCE, AN_AUTHORITY, length)),
            extension(KEY_USAGE, true, SIGNS_CERTIFICATES),
        ];
        if (permitted.length > 0) {
            const subtrees = permitted.map((name) =>
                write(SEQUENCE, write(implicit(2), utf8(name))),
            );
            const constraints = write(SEQUENCE, write(explicit(0), ...subtrees));
            written.push(extension(NAME_CONSTRAINTS, true, constraints));
        }
        return write(SEQUENCE, ...written, identified(spki));
    }
}

/** The four bytes of `value`, a whole number a `u32` holds, the greatest first. */
function fourBytes(value: number): Bytes {
    const bytes = new Uint8Array(4);
    new DataView(bytes.buffer).setUint32(0, value);
    return bytes;
}
