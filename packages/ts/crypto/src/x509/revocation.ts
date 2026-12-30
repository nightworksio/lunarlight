// The certificates an authority takes back: its certificate revocation list (RFC 5280, section 5),
// read within bounds, and where a certificate says its issuer publishes one (section 4.2.1.13), as
// the Rust crate's `x509::RevocationList` reads them.
//
// A list is read whole, in DER's one spelling: the algorithm it is signed under named the same
// inside the signed part as outside it, the name of the authority that wrote it, when it was
// written and when the next one comes, which section 5.1.2.5 has every list say, and the serial
// number of each certificate it takes back. Why each was taken back is read past: one that is only
// held is taken back as long as the list says so.
//
// An extension the list or an entry of it marks critical is one that changes what the list says:
// that it holds only the changes since another one, only some of the authority's certificates, or
// another authority's (sections 5.2.4, 5.2.5 and 5.3.3). None is read here, so such a list answers
// for no certificate, and a chain it was given for is refused as one nobody answered for. Those
// three change it whether they are marked or not, and a list of a part that is not marked as one is
// no whole list: it would answer that a certificate of another part is good.

import { type Bytes, same, secondsOf } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';

import { BIT_STRING, INTEGER, Reader, SEQUENCE, bits, explicit, whole } from '../der.ts';
import type { Certificate, Extension, Name } from '../x509.ts';
import { X509Error } from './errors.ts';
import { moment } from './fields.ts';
import { generalName } from './names.ts';
import { type Sealed, extensionsOf, name, serialOf, signedOf } from './parts.ts';

/** The most bytes a revocation list is read from: room for the ten thousands of certificates a public authority takes back. */
export const MOST_LIST_BYTES: number = 1024 * 1024;

/**
 * The extensions that change what a list says, which RFC 5280 has every authority mark critical:
 * that it holds only the changes since another one, that it holds a part of the certificates or
 * another authority's, and whose certificate an entry is of.
 */
const CHANGING: ReadonlySet<string> = new Set(['2.5.29.27', '2.5.29.28', '2.5.29.29']);

/** The version of a list that writes its version, the `INTEGER` 1. */
const VERSION_2 = 1;

/** What a revocation list is read into. */
interface Parts {
    readonly sealed: Sealed;
    readonly issuer: Name;
    readonly thisUpdate: number;
    readonly nextUpdate: number;
    readonly revoked: ReadonlySet<string>;
    readonly understood: boolean;
}

/**
 * The certificates one authority takes back, as it says so at one time. It says nothing until its
 * signature is checked, which `Check.against` does with the key of the authority that signed the
 * certificate it is asked about.
 */
export class RevocationList {
    readonly #parts: Parts;

    private constructor(parts: Parts) {
        this.#parts = parts;
    }

    /**
     * The list `der` is, alone. It throws an {@link X509Error} of `unreadable_list` where it is
     * longer than {@link MOST_LIST_BYTES}, or is not one list in DER that says when the next one
     * comes, with nothing after it.
     */
    static read(der: Bytes): RevocationList {
        if (der.length <= MOST_LIST_BYTES) {
            try {
                // A copy: what a caller changes in its bytes is not what was read.
                return new RevocationList(read(new Uint8Array(der)));
            } catch {
                // What a part of it is refused as says nothing more of a list.
            }
        }
        throw new X509Error('unreadable_list');
    }

    /** The name of the authority that wrote it. */
    issuer(): Name {
        return this.#parts.issuer;
    }

    /** The second it was written at, in seconds since the Unix epoch. */
    thisUpdate(): number {
        return this.#parts.thisUpdate;
    }

    /** The second the next one is written by, in seconds since the Unix epoch: the last one it answers at. */
    nextUpdate(): number {
        return this.#parts.nextUpdate;
    }

    /** Whether it answers at `now`: from the second it was written at through the one the next is written by. */
    holdsAt(now: Date): boolean {
        // No second at all is within no dates.
        const second = secondsOf(now) ?? Number.NaN;
        return this.#parts.thisUpdate <= second && second <= this.#parts.nextUpdate;
    }

    /** Whether it holds nothing that changes what it says and is not read here, marked critical or not: a list that does answers for no certificate. */
    understood(): boolean {
        return this.#parts.understood;
    }

    /** How many certificates it takes back. */
    get size(): number {
        return this.#parts.revoked.size;
    }

    /**
     * Whether it names `certificate`'s serial number, which says it is taken back where this is its
     * issuer's list and its signature holds: neither is asked here.
     */
    names(certificate: Certificate): boolean {
        return this.#parts.revoked.has(
            written([certificate.serial(), certificate.negativeSerial()]),
        );
    }

    /** Whether it may answer at `now` for the certificates of `authority`, once its signature is the authority's. @internal */
    answersFor(authority: Certificate, now: Date): boolean {
        return (
            this.#parts.understood &&
            this.holdsAt(now) &&
            this.#parts.issuer.is(authority.subject()) &&
            authority.maySignLists()
        );
    }

    /** What of it is signed, for the key of an authority to be held to. @internal */
    sealed(): Sealed {
        return this.#parts.sealed;
    }

    /** Shows how many certificates it takes back: ten thousands of serial numbers say nothing to a log. */
    toString(): string {
        return `RevocationList { revoked: ${String(this.size)} }`;
    }
}

/** The serial number `serial`, its magnitude and whether it is negative, as a set holds one. */
function written([magnitude, negative]: readonly [Bytes, boolean]): string {
    return `${String(negative)} ${hex(magnitude)}`;
}

/** What the list `der` holds. It throws where it is not one. */
function read(der: Bytes): Parts {
    const outer = new Reader(whole(der, SEQUENCE));
    const signed = outer.any();
    const algorithm = outer.any();
    const signature = bits(outer.element(BIT_STRING));
    if (signed?.tag !== SEQUENCE || algorithm?.tag !== SEQUENCE || signature === undefined) {
        return unread();
    }
    ended(outer);
    const list = new Reader(signed.content);
    // Version 1 writes no version and has no extensions.
    const version = list.version();
    const inner = list.any();
    if (
        (version ?? VERSION_2) !== VERSION_2 ||
        inner === undefined ||
        !same(inner.encoded, algorithm.encoded)
    ) {
        return unread();
    }
    const signedWith = signedOf(algorithm.content, 'lenient');
    const issuer = name(list);
    const thisUpdate = moment(list) ?? unread();
    const nextUpdate = moment(list) ?? unread();
    const revoked = new Set<string>();
    const extensions: Extension[] = [];
    const entries = new Reader(list.optional(SEQUENCE));
    while (!entries.empty()) {
        const entry = new Reader(entries.element(SEQUENCE) ?? unread());
        revoked.add(written(serialOf(entry.element(INTEGER) ?? unread())));
        if (moment(entry) === undefined) {
            return unread();
        }
        if (!entry.empty()) {
            for (const extension of extensionsOf(entry.any()?.encoded ?? unread())) {
                extensions.push(extension);
            }
        }
        ended(entry);
    }
    const listed = list.optional(explicit(0));
    if (listed !== undefined) {
        extensions.push(...extensionsOf(version === undefined ? unread() : listed));
    }
    ended(list);
    return {
        sealed: { with: signedWith, bytes: signed.encoded, signature },
        issuer,
        thisUpdate,
        nextUpdate,
        revoked,
        understood: !extensions.some(
            (extension) => extension.critical() || CHANGING.has(extension.oid()),
        ),
    };
}

/** Refuses what is left of a structure that must end. */
function ended(reader: Reader): void {
    if (!reader.empty()) {
        unread();
    }
}

function unread(): never {
    throw new X509Error('unreadable_list');
}

/**
 * The URIs of the points `value` lists that hold an authority's whole list, in their order, and
 * none where it is not written as RFC 5280 writes it. @internal
 */
export function points(value: Bytes): string[] {
    const listed = new Reader(whole(value, SEQUENCE));
    const found: string[] = [];
    while (!listed.empty()) {
        const written = listed.element(SEQUENCE);
        if (written === undefined) {
            return [];
        }
        const point = new Reader(written);
        // After it, `[1]` says for which reasons alone it holds the list, and `[2]` which other
        // authority writes it.
        const named = point.optional(explicit(0));
        const names = new Reader(
            point.empty() ? new Reader(named).optional(explicit(0)) : undefined,
        );
        while (!names.empty()) {
            const element = names.any();
            if (element === undefined) {
                return [];
            }
            const one = generalName(element.tag, element.content);
            if (one?.kind === 'uri') {
                found.push(one.text);
            }
        }
    }
    return found;
}
