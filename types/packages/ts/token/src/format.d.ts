import { type Bytes } from '../../bytes/src/index.ts';
/** The parts of a token that was read, before anything it says is believed. */
export interface Parts {
    /** The id of the key it is signed under. */
    readonly keyId: string;
    /** What it is for. */
    readonly purpose: string;
    /** When it was issued, in seconds since 1970. */
    readonly issued: number;
    /** When it expires, in seconds since 1970. */
    readonly expires: number;
    /** The caller's subject, where it has one. */
    readonly subject: string | undefined;
    /** The token up to its last `.`, which the signature is made over after `LABEL`. */
    readonly signed: string;
    /** The signature's bytes. */
    readonly signature: Bytes;
}
/**
 * The parts of `token`; refused as `unknown_version` where its first part is `VERSION_PREFIX` and
 * digits other than `TOKEN_VERSION`'s, and as `malformed` where it is no token of this form.
 */
export declare function read(token: string): Parts;
/** The token's parts up to its signature, joined as a token writes them. */
export declare function unsigned(keyId: string, purpose: string, issued: number, expires: number, nonce: Uint8Array, subject: string | undefined): string;
/** What a token's signature is made over: `LABEL`, then `unsigned`. */
export declare function signed(unsigned: string): Bytes;
/** Whether `text` is 1 to `MOST_NAME_BYTES` of the ASCII letters, digits, `-` and `_`. */
export declare function name(text: string): boolean;
/** The instant `second` seconds after 1970. */
export declare function at(second: number): Date;
