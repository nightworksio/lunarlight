// Google's status list of the keys that attest Android keys: the certificates it no longer vouches
// for, as the Rust crate's `StatusList` reads it.
//
// Google publishes the list at `https://android.googleapis.com/attestation/status` as JSON, an
// object whose `entries` name each certificate by its serial number, each with its `status` and
// `reason`. A certificate it names, revoked or suspended, vouches for nothing: its key leaked, or
// the phones it was given to are not what they say. The list is the caller's to fetch, as often as
// it likes, and to hand to the relying party as it hands the roots; nothing here fetches it.
//
// Google documents each serial number as lower-case hexadecimal with no leading zeros, one of digits
// alone too, and yet more than half the list is numbers of 17 to 20 digits with no letter among
// them, as decimal numbers of 64 bits are written and hexadecimal ones hardly ever. So an entry of
// digits alone names the certificate of either reading: a revoked key taken for a good one is the
// worse fault, and a serial number of 64 random bits is one of a thousand such entries by chance
// once in some 10^16 certificates.
//
// A serial number is read case-blind and with any leading zeros, so a list written otherwise names
// the same certificates. Members of the list and of an entry that are not read here are passed
// over, so a list Google adds to is read as it was.

import { jsonMembers, jsonUnique, lower, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import type { x509 } from '@nightworksio/lunarlight-crypto';

import { MOST_CONFIGURATION_BYTES } from './bounds.ts';
import { refuse } from './error.ts';

/** The certificates Google's status list names, by their serial numbers. */
export class StatusList {
    readonly #serials: ReadonlySet<string>;

    private constructor(serials: ReadonlySet<string>) {
        this.#serials = serials;
    }

    /**
     * The list `json` holds, as Google writes it, within `MOST_CONFIGURATION_BYTES`. It throws a
     * `WebAuthnError` of `status_list` where `json` is longer, is not an object whose `entries` is
     * an object of objects, or names an entry by what is no serial number in hexadecimal.
     */
    static read(json: string | Uint8Array): StatusList {
        const bytes = typeof json === 'string' ? utf8(json) : json;
        if (bytes.length > MOST_CONFIGURATION_BYTES) {
            return refuse('status_list');
        }
        return StatusList.of(jsonUnique(bytes) ?? refuse('status_list'));
    }

    /** The list `value` is, as {@link StatusList.read} reads it. @internal */
    static of(value: unknown): StatusList {
        const entries = jsonMembers(jsonMembers(value)?.['entries']) ?? refuse('status_list');
        const serials = new Set<string>();
        for (const [serial, entry] of Object.entries(entries)) {
            if (jsonMembers(entry) === undefined) {
                return refuse('status_list');
            }
            serials.add(written(serial) ?? refuse('status_list'));
        }
        return new StatusList(serials);
    }

    /**
     * Whether it names `certificate`, which then vouches for nothing: by its serial number in
     * hexadecimal, or in decimal, as an entry of digits alone may be either.
     */
    revokes(certificate: x509.Certificate): boolean {
        const sign = certificate.negativeSerial() ? '-' : '';
        const serial = BigInt(`0x${hex(certificate.serial())}`);
        return [16, 10].some((base) => this.#serials.has(`${sign}${serial.toString(base)}`));
    }

    /**
     * The list as JSON writes it for the Rust crate: `entries` naming each certificate by its serial
     * number, each entry an object with nothing read in it. @internal
     */
    written(): Readonly<Record<string, unknown>> {
        return { entries: Object.fromEntries([...this.#serials].map((serial) => [serial, {}])) };
    }

    /** How many entries it holds, each of which names a certificate. */
    get size(): number {
        return this.#serials.size;
    }

    /** Shows how many certificates it names: thousands of serial numbers say nothing to a log. */
    toString(): string {
        return `StatusList { serials: ${String(this.#serials.size)} }`;
    }
}

/**
 * The serial number `text` writes, a `-` and hexadecimal digits or the digits alone, as the list
 * writes it: in lower case, with no leading zeros. Nothing where it is no such number. @internal
 */
export function written(text: string): string | undefined {
    const sign = text.startsWith('-') ? '-' : '';
    const digits = text.slice(sign.length);
    if (!/^[0-9a-fA-F]+$/.test(digits)) {
        return undefined;
    }
    const trimmed = digits.replace(/^0+/, '');
    return `${sign}${trimmed === '' ? '0' : lower(trimmed)}`;
}
