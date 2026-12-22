import type { x509 } from '../../crypto/src/index.ts';
/** The certificates Google's status list names, by their serial numbers. */
export declare class StatusList {
    #private;
    private constructor();
    /**
     * The list `json` holds, as Google writes it, within `MOST_CONFIGURATION_BYTES`. It throws a
     * `WebAuthnError` of `status_list` where `json` is longer, is not an object whose `entries` is
     * an object of objects, or names an entry by what is no serial number in hexadecimal.
     */
    static read(json: string | Uint8Array): StatusList;
    /** The list `value` is, as {@link StatusList.read} reads it. @internal */
    static of(value: unknown): StatusList;
    /** Whether it names `certificate`, which then vouches for nothing. */
    revokes(certificate: x509.Certificate): boolean;
    /**
     * The list as JSON writes it for the Rust crate: `entries` naming each certificate by its serial
     * number, each entry an object with nothing read in it. @internal
     */
    written(): Readonly<Record<string, unknown>>;
    /** How many certificates it names. */
    get size(): number;
    /** Shows how many certificates it names: thousands of serial numbers say nothing to a log. */
    toString(): string;
}
/**
 * The serial number `text` writes, a `-` and hexadecimal digits or the digits alone, as the list
 * writes it: in lower case, with no leading zeros. Nothing where it is no such number. @internal
 */
export declare function written(text: string): string | undefined;
